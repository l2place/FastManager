# Releasing FastManager

FastManager is distributed through **GitHub Releases**. Each release carries the
setup / installer files for Windows, Linux and macOS. The repository includes a
workflow that builds everything, attaches the installers and publishes the
release page automatically.

Repository: <https://github.com/l2place/FastManager>

---

## Option A — automatic (recommended)

`.github/workflows/release.yml` runs on any tag that starts with `v`
(for example `v1.0.0`) or when triggered manually from the **Actions** tab.

What it does, for each platform:

| Runner | Artifacts attached to the release |
|---|---|
| `windows-latest` | `FastManager_1.0.0_x64-setup.exe` (NSIS) and `FastManager_1.0.0_x64_en-US.msi` |
| `ubuntu-22.04` | `.deb`, `.rpm` and `.AppImage` |
| `macos-latest` | `.dmg` for Apple Silicon (`aarch64`) and Intel (`x86_64`) |

Steps:

1. Bump the version in **all three** places (they must match):
   - `package.json` → `version`
   - `src-tauri/Cargo.toml` → `package.version`
   - `src-tauri/tauri.conf.json` → `version`
2. Update `CHANGELOG.md`.
3. Commit and push to `main`.
4. Tag and push:

   ```bash
   git tag v1.0.0
   git push origin v1.0.0
   ```

5. The workflow builds four jobs (Windows, Linux, macOS Apple Silicon, macOS
   Intel) into a draft release named `FastManager v1.0.0`, then the final
   **Publish release page** job publishes it with all installers attached.
6. Open **GitHub → Releases** to see the live release page. You can still edit
   its title/body afterwards if you want to add extra notes.

You can also start the same pipeline without a tag: **Actions → Release → Run
workflow** builds the version in `package.json` and publishes the page.

The installer itself shows the MIT license during setup and is signed only if
you configure code-signing secrets (see below).

### Optional: code signing secrets

Unsigned installers work but Windows SmartScreen and macOS Gatekeeper will warn
users. To sign, add repository secrets and pass them to the build:

| Secret | Used for |
|---|---|
| `TAURI_SIGNING_PRIVATE_KEY` / `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | Tauri updater signatures (optional, no updater configured yet) |
| `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY`, `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID` | macOS signing and notarisation |
| `WINDOWS_CERTIFICATE`, `WINDOWS_CERTIFICATE_PASSWORD` | Windows Authenticode signing |

The workflow forwards `GITHUB_TOKEN` already; add the others as env variables on
the `tauri-action` step if you obtain certificates.

---

## Option B — manual release from your machine

Build locally on the target operating system:

```bash
npm ci
npm run tauri build
```

Outputs:

| Platform | Path |
|---|---|
| Windows NSIS | `src-tauri/target/release/bundle/nsis/FastManager_1.0.0_x64-setup.exe` |
| Windows MSI | `src-tauri/target/release/bundle/msi/FastManager_1.0.0_x64_en-US.msi` |
| Linux | `src-tauri/target/release/bundle/{deb,rpm,appimage}/…` |
| macOS | `src-tauri/target/release/bundle/dmg/FastManager_1.0.0_*.dmg` |

Then on GitHub:

1. Go to **Releases → Draft a new release**.
2. Create tag `v1.0.0` (target `main`).
3. Title: `FastManager v1.0.0`.
4. Describe the release (see `CHANGELOG.md`).
5. Drag the setup files from the table above into the upload area.
6. Press **Publish release**.

---

## What the Windows installer includes

- Publisher **l2place**, homepage `https://github.com/l2place/FastManager`, copyright © 2026 l2place.
- NSIS Modern UI flow: Welcome → MIT license → Choose Install Location (default `C:\Program Files\FastManager`, editable or Browse) → Finish.
- Pixel twin-chevron FastManager icon on the setup, uninstaller and installed app.
- Start Menu shortcut, optional desktop shortcut and uninstaller.
- Registers the app for Windows Search / Default Apps (`Capabilities`, `RegisteredApplications`, `App Paths`) and registers `Applications\fastmanager.exe\SupportedTypes` for `.torrent` and `.magnet` so the first open shows the Windows **How do you want to open this file?** chooser with FastManager listed. Legacy `OpenWithProgids` values are removed on upgrade and uninstall.
- Installs per-machine to `C:\Program Files\FastManager` by default (requires admin).

## Release checklist

- [ ] Version matches in `package.json`, `Cargo.toml`, `tauri.conf.json`
- [ ] `npm run build` and `cargo test --manifest-path src-tauri/Cargo.toml --test engines -- --test-threads=1` pass
- [ ] `CHANGELOG.md` updated
- [ ] Release notes mention new features and fixes
- [ ] Setup files attached to the release (`.exe` at minimum for Windows)
- [ ] (Optional) SHA-256 checksums listed in the notes — generate with `certutil -hashfile FastManager_1.0.0_x64-setup.exe SHA256` or `sha256sum`
