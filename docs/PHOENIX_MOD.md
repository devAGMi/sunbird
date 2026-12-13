# PhoenixMod — Windows local proof of concept

Experimental branch; not a release. Use only an existing, officially enabled Discord Stable Phoenix installation. No access, expiry or account-perk patches are intended. The desktop startup no longer installs the access/notification/expiry and selected account-perk hooks. The existing upstream API and remaining UI hooks are retained for now; this is not yet a full audit or removal of unrelated code.

## Build

From the repository root, on Windows x64:

```powershell
cargo build --release --locked -p phoenix-loader -p phoenix-inject -p sigscan
cargo test --locked -p phoenix-runtime-desktop config::tests
```

The experimental launcher requires a local DLL, recognizes only the official Stable installation, and never invokes the alternative installer. Do not use upstream binary releases with this branch.

## Local test

Close Discord from the tray before testing. Run the local script, which checks the currently selected build's official signature and known SHA-256 first. Mod settings are stored under Discord's Phoenix data folder in `phoenix-mod`, not mixed with existing Sunbird settings. Original Discord shortcuts are unchanged. To revert, close Discord and use its normal shortcut. Do not use automatic upstream updates or remote plugin installs during the proof of concept.

```powershell
.\scripts\phoenix-mod-test.ps1
```

Expected first milestone: Discord starts normally, retains official account access, and the existing Sunbird settings page is available. UI labels are intentionally unchanged. The theme and translation plugins are not included in the first loader-only test. The original project retains its EUPL-1.2 license.

## Validation

Reported by the tester: Phoenix Stable 2.0.101321 x86-64; Authenticode valid; sigscan exit 0 (135 checks, including non-applicable checks). The tester confirmed that the modified launcher starts official Discord normally and the Sunbird settings are visible. Revalidate a newer build before loading.

## Local plugins (stage 2)

With Discord closed, install Binaryen (ensure `wasm-opt --version` works, or set `WASM_OPT` to the executable path). Rustup will select the nightly toolchain specified in plugins/rust-toolchain.toml for the wasm build.

```powershell
.\scripts\phoenix-mod-plugins.ps1
.\scripts\phoenix-mod-test.ps1
```

The script builds only desktop-themes and translate, validates both packed component headers, copies them to the isolated plugins folder, and seeds two example CSS themes without overwriting user files. Use -BuildOnly to build without installing. No upstream catalog is required. Normal Discord startup remains unchanged.

In User Settings -> Sunbird -> Plugins, enable desktop-themes if needed. Use the Themes tab for local .theme.css files or desktop-themes settings for presets. Use one theme mechanism at a time. The file format supports Phoenix semantic tokens, not arbitrary Electron CSS.

Translate is disabled by default. Enable it explicitly, select the provider and destination language (Spanish by default), then right-click a text message and choose Translate. LibreTranslate uses a local server at http://127.0.0.1:5000/translate by default; start your own server first or configure a trusted HTTPS endpoint. DeepL API Free/Pro require your own API key. No embedded provider key or silent fallback. Message content is sent only to the selected provider when manually requested or when its channel ID is explicitly configured. A local server can keep translation local. Automatic channels default to empty.

No Windows build or live plugin test of stage 2 has been performed by the maintainer of this patch. Do not use the upstream updater/catalog in this experimental branch.
