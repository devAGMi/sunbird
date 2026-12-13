use std::cell::RefCell;

use sunbird::plugin::{
   gateway::{
      Filter,
      Payload,
      Subscription,
      subscribe,
   },
   http::{
      Method as HttpMethod,
      Request as HttpRequest,
      fetch,
   },
   log::{
      Level,
      write,
   },
   ui::{
      Action,
      Choice as UiChoice,
      Decorator,
      MessageAction,
      Piece,
      Rendered,
      add_message_action,
      decorate,
   },
};
use sunbird_sdk::{
   Decoration,
   Event,
};

#[derive(Clone, Copy, sunbird_sdk::Choice)]
enum Service {
   #[choice(value = "libretranslate", label = "LibreTranslate (local or self-hosted)")]
   LibreTranslate,
   #[choice(value = "deepl-free", label = "DeepL API Free")]
   DeepLFree,
   #[choice(value = "deepl-pro", label = "DeepL API Pro")]
   DeepLPro,
}

#[derive(sunbird_sdk::Settings)]
struct Options {
   #[setting(
      key = "channels",
      title = "Automatic translation channels",
      description = "Comma-separated channel IDs. Empty = manual translation only. Text is sent to the selected provider.",
      default = ""
   )]
   channels: String,
   #[setting(
      key = "target",
      title = "Target language",
      description = "Language code, e.g. es, en, ja",
      default = "es"
   )]
   target: String,
   #[setting(key = "service", title = "Service", default = Service::LibreTranslate)]
   service: Service,
   #[setting(
      key = "libreEndpoint",
      title = "LibreTranslate endpoint",
      description = "Full /translate URL. Use HTTPS for remote hosts or HTTP on localhost:5000.",
      default = "http://127.0.0.1:5000/translate"
   )]
   libre_endpoint: String,
   #[setting(key = "libreKey", title = "LibreTranslate API key", default = "", secret)]
   libre_key: String,
   #[setting(key = "deepLKey", title = "DeepL API key", default = "", secret)]
   deepl_key: String,
}

const MAX_NOTES: usize = 512;

#[derive(sunbird_sdk::FromJson)]
struct DetectedLanguage {
   language: String,
}

#[derive(sunbird_sdk::FromJson)]
struct LibreResponse {
   #[json(rename = "translatedText")]
   translated_text: String,
   #[json(rename = "detectedLanguage")]
   detected_language: Option<DetectedLanguage>,
}

#[derive(sunbird_sdk::ToJson)]
struct LibreBody {
   q: String,
   source: String,
   target: String,
   format: String,
   api_key: String,
}

#[derive(sunbird_sdk::FromJson)]
struct DeepLResponse {
   translations: Vec<DeepLTranslation>,
}

#[derive(sunbird_sdk::FromJson)]
struct DeepLTranslation {
   text: String,
   detected_source_language: String,
}

#[derive(sunbird_sdk::ToJson)]
struct DeepLBody {
   text: Vec<String>,
   target_lang: String,
}

struct Translation {
   text: String,
   from: String,
}

thread_local! {
   static NOTES: RefCell<Vec<(u64, String)>> = const { RefCell::new(Vec::new()) };
   static DECORATOR: RefCell<Option<Decorator>> = const { RefCell::new(None) };
   static HOOKS: RefCell<Option<Subscription>> = const { RefCell::new(None) };
   static ACTION: RefCell<Option<Action>> = const { RefCell::new(None) };
}

fn base_language(code: &str) -> String {
   code.split('-').next().unwrap_or(code).to_ascii_lowercase()
}

fn libre_url_allowed(url: &str) -> bool {
   if url.chars().any(|c| c.is_whitespace() || c.is_control()) || url.contains(['\\', '?', '#', '@']) {
      return false;
   }
   if url.starts_with("https://") {
      return url.strip_prefix("https://").is_some_and(|rest| {
         rest.split_once('/').is_some_and(|(host, path)| !host.is_empty() && !path.is_empty())
      });
   }
   // Plain HTTP is only for the local default server, not remote services.
   ["http://127.0.0.1:5000/", "http://localhost:5000/"]
      .iter().any(|prefix| url.starts_with(*prefix))
}

async fn post(url: String, body: String, mut headers: Vec<(String, String)>) -> Result<String, String> {
   headers.push(("Content-Type".to_owned(), "application/json".to_owned()));
   let response = fetch(HttpRequest {
      method: HttpMethod::Post,
      url,
      headers,
      body: Some(body.into_bytes()),
   })
   .await
   .map_err(|_| "Could not reach the selected translation provider".to_owned())?;
   if response.status != 200 {
      return Err(format!("Translation provider returned HTTP {}", response.status));
   }
   String::from_utf8(response.body).map_err(|_| "Invalid UTF-8 response".to_owned())
}

async fn translate(text: &str, target: &str, options: &Options) -> Result<Translation, String> {
   match options.service {
      Service::LibreTranslate => {
         let url = options.libre_endpoint.trim();
         if !libre_url_allowed(url) {
            return Err("Use an HTTPS translation URL or the local port 5000".to_owned());
         }
         let body = LibreBody {
            q: text.to_owned(),
            source: "auto".to_owned(),
            target: base_language(target),
            format: "text".to_owned(),
            api_key: options.libre_key.trim().to_owned(),
         }.to_json();
         let response = post(url.to_owned(), body, vec![]).await?;
         let parsed = LibreResponse::parse(&response).ok_or("Invalid LibreTranslate response")?;
         Ok(Translation {
            text: parsed.translated_text,
            from: parsed.detected_language.map(|lang| lang.language).unwrap_or_default(),
         })
      },
      Service::DeepLFree | Service::DeepLPro => {
         let key = options.deepl_key.trim();
         if key.is_empty() {
            return Err("Configure your DeepL API key first".to_owned());
         }
         let url = match options.service {
            Service::DeepLFree => "https://api-free.deepl.com/v2/translate",
            _ => "https://api.deepl.com/v2/translate",
         };
         let target_lang = match target.to_ascii_uppercase().as_str() {
            "EN" => "EN-US".to_owned(),
            "PT" => "PT-BR".to_owned(),
            other => other.to_owned(),
         };
         let body = DeepLBody { text: vec![text.to_owned()], target_lang }.to_json();
         let response = post(url.to_owned(), body, vec![
            ("Authorization".to_owned(), format!("DeepL-Auth-Key {key}")),
         ]).await?;
         let parsed = DeepLResponse::parse(&response).ok_or("Invalid DeepL response")?;
         let first = parsed.translations.into_iter().next().ok_or("Empty DeepL response")?;
         Ok(Translation { text: first.text, from: first.detected_source_language })
      },
   }
}

fn show_under(id: u64, text: String) {
   NOTES.with_borrow_mut(|notes| {
      notes.retain(|(key, _)| *key != id);
      notes.push((id, text));
      if notes.len() > MAX_NOTES {
         notes.remove(0);
      }
   });
   DECORATOR.with_borrow(|slot| {
      if let Some(decorator) = slot.as_ref() {
         decorator.invalidate(Some(id));
      }
   });
}

async fn translate_message(id: u64, content: &str, quiet: bool) {
   if content.trim().is_empty() {
      return;
   }
   let options = Options::load();
   let target = options.target.trim();
   let target = if target.is_empty() { "es" } else { target };
   let translation =
      match translate(content.trim(), target, &options).await {
         Ok(translation) => translation,
         Err(err) => {
            if !quiet {
               show_under(id, format!("Translation failed: {err}"));
            } else {
               write(Level::Warn, &format!("translating {id}: {err}"));
            }
            return;
         },
      };
   if base_language(&translation.from) == base_language(target)
      || translation.text.trim() == content.trim()
   {
      if !quiet {
         show_under(id, format!("Already in {target}"));
      }
      return;
   }
   let label = if translation.from.is_empty() { "auto" } else { &translation.from };
   show_under(id, format!("{} ({label})", translation.text));
}

struct Translate;

#[sunbird_sdk::plugin(
   settings: Options,
   grants: [gateway, http],
   enabled: false,
   description: "Opt-in manual or per-channel translation using your LibreTranslate server or official DeepL API",
   warning: "Selected message text is sent to your configured provider. Automatic translation is off until channel IDs are set.",
   version: "0.3.1",
   author: "amaanq",
)]
impl Plugin for Translate {
   async fn init() -> Result<(), String> {
      let subscription = subscribe(0, Event::MessageCreate.name(), Filter {
         channel: None,
         guild:   None,
         author:  None,
      })?;
      let decorator = decorate(0, Decoration::MessageContent.name(), 0)?;
      let action = add_message_action(0, &MessageAction {
         row:         UiChoice {
            label:  "Translate".to_owned(),
            icon:   None,
            danger: false,
         },
         priority:    0,
         conditional: true,
         children:    vec![],
      })?;
      DECORATOR.set(Some(decorator));
      HOOKS.set(Some(subscription));
      ACTION.set(Some(action));
      Ok(())
   }

   async fn gateway_event(_tag: u32, payload: &Payload) {
      let Some(message) = payload.message() else {
         return;
      };
      let Some(id) = message.id() else {
         return;
      };
      let Some(channel) = message.channel() else {
         return;
      };
      let options = Options::load();
      let enabled = options
         .channels
         .split(',')
         .filter_map(|part| part.trim().parse::<u64>().ok())
         .any(|id| id == channel);
      if !enabled {
         return;
      }
      let content = message.content().unwrap_or_default();
      translate_message(id, &content, true).await;
   }

   fn action_visible(_tag: u32, message: &sunbird::plugin::entities::Message) -> bool {
      message
         .content()
         .is_some_and(|content| !content.trim().is_empty())
   }

   async fn message_action(
      _tag: u32,
      _child: Option<u32>,
      message: &sunbird::plugin::entities::Message,
   ) {
      let Some(id) = message.id() else {
         return;
      };
      let content = message.content().unwrap_or_default();
      translate_message(id, &content, false).await;
   }

   fn render(_tag: u32, id: u64) -> Option<Rendered> {
      NOTES.with_borrow(|notes| {
         notes.iter().find(|(key, _)| *key == id).map(|(_, text)| {
            Rendered {
               pieces: vec![Piece {
                  text:  text.clone(),
                  color: None,
                  icons: vec![],
               }],
               tint:   None,
            }
         })
      })
   }
}
