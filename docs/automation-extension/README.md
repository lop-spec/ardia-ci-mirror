# Automation extension (policy-installed fork copy)

This folder holds the fork's own repackaged copy of the Playwright background extension and the update feed for the Windows policy-install route (M4.A in `fork-notes/06-consensus-final.md`, ordered by `fork-notes/07-final-ruling.md`).

Status: artifacts built and self-checked; the Windows policy probe has **not** been executed yet. Do not treat this route as verified until the probe checklist in `FORK/README.md` is filled in.

- Extension ID: `jjhakbmjfbigcfkflhlcocofcchnfefl`
- Version: `0.4.0.8`
- CRX: `pi-background.crx` (CRX3, RSA-2048 SHA-256, signature verified against `public-key.b64.txt`)
- Update feed: `update.xml` (served from `https://raw.githubusercontent.com/lop-spec/ardia/fork/windows-stability/docs/automation-extension/update.xml`)
- Codebase: `https://raw.githubusercontent.com/lop-spec/ardia/fork/windows-stability/docs/automation-extension/pi-background.crx`

Differences from the user-installed unpacked extension:

- Manifest `key` stripped; the CRX is signed with a fork-owned RSA key. The private key stays on the maintainer machine and is never committed or uploaded.
- `pi-background-config.mjs` inside the CRX rewrites `extensionId` to the fork ID above.
- `pi-background-pairing.json` is not packed.
- Playwright `LICENSE` is kept inside the CRX.

## Policy key and values

Only these registry values are written under `HKCU\Software\Policies\Helium`:

- `ExtensionSettings\<id>` (REG_SZ):
  - `normal_installed` (preferred, keeps the user able to disable the extension in the UI):
    `{"installation_mode":"normal_installed","update_url":"https://raw.githubusercontent.com/lop-spec/ardia/fork/windows-stability/docs/automation-extension/update.xml"}`
  - `force_installed` (fallback if the probe shows only this removes the debug bar):
    `{"installation_mode":"force_installed","update_url":"https://raw.githubusercontent.com/lop-spec/ardia/fork/windows-stability/docs/automation-extension/update.xml"}`
- Equivalent list form: `ExtensionInstallForcelist` value `<id>;<update_url>` (only if the probe needs it).

## One-shot commands

Run from the repository root in a normal (non-elevated) session; back up to a private folder outside the repository:

```powershell
.\scripts\windows\automation-policy-install.ps1 -Mode normal_installed -BackupDir C:\private\helium-backup -PiExtensionDir "$env:LOCALAPPDATA\Ardia\Extensions\playwright-background" -PiVendorDir C:\path\to\pi\vendor\playwright-extension
```

The install script exports `HKCU\Software\Policies\Helium` when it exists, records whether the key existed before, backs up both `pi-background-config.mjs` files, rewrites only their `extensionId` literal, and writes `restore-manifest.json` in the backup folder.

```powershell
.\scripts\windows\automation-policy-uninstall.ps1 -BackupDir C:\private\helium-backup
```

The uninstall script removes only the value written for this extension, removes the policy keys it created when they were absent before, restores both Pi config files from backup, and verifies the value is gone and the old extension ID is back.

## Tradeoffs and risks

- The policy route relies on Chromium suppressing the debugger infobar for policy-location extensions (`debugger_api.cc`, `IsPolicyLocation`, crbug.com/41302695). No engine patch, no global switch, no UI auto-dismiss is used.
- `force_installed` can make the extension non-disableable in the UI; `normal_installed` is preferred so the user keeps control. The probe must confirm which mode suppresses the infobar.
- Self-hosted force install may be restricted on non-domain Windows; if the probe fails there, fall back per `fork-notes/07-final-ruling.md` (D, then BLOCKED record).
- Changing the extension ID means the Pi background worker's `extensionId` must match the new ID (both copies above). The pairing file is untouched and never committed.
- This route is opt-in and reversible; nothing here is written to the user's live profile or registry by the repository itself.
