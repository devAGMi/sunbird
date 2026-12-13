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

Reported by the tester: Phoenix Stable 2.0.101321 x86-64; Authenticode valid; sigscan exit 0 (135 checks, including non-applicable checks). No runtime test of this branch yet. Revalidate a newer build before loading.
