# Contributing to FastManager

Thanks for wanting to make FastManager better! This project is open source under the MIT license and contributions of every size are welcome — bug reports, docs fixes, translations, UI polish, engine work.

The project lives at **https://github.com/l2place/FastManager**.

## Ground rules

- Be kind and constructive. See [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md).
- One pull request = one topic. Small, focused PRs are reviewed much faster.
- Keep the simplified UI simple. FastManager deliberately keeps its main screen to five destinations (Home, Downloads, Torrents, Website, Settings); new features should fit that shape or be tucked into Settings.
- Never commit personal data: API tokens, proxy passwords, `node_modules/`, `dist/`, `src-tauri/target/`, downloaded files or local databases. `.gitignore` already covers them.

## Development setup

### Prerequisites

| Tool | Version | Notes |
|---|---|---|
| Node.js | 18+ (22 recommended) | includes npm |
| Rust | stable 1.77+ | via [rustup](https://rustup.rs) |
| Platform tooling | see below | Tauri 2 requirements |

- **Windows:** Visual Studio Build Tools with the *Desktop development with C++* workload and WebView2 (included in Windows 11).
- **Linux (Ubuntu/Debian):**

  ```bash
  sudo apt-get install -y libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev \
    patchelf libssl-dev libxdo-dev build-essential curl wget file
  ```

- **macOS:** Xcode Command Line Tools (`xcode-select --install`).

### One-command bootstrap

```powershell
# Windows PowerShell
powershell -ExecutionPolicy Bypass -File scripts/setup.ps1
```

```sh
# Linux / macOS
sh scripts/setup.sh
```

The script checks that Node and Rust are installed, installs the npm dependencies and runs a first type-check. Pass `--build` (PowerShell: `-Build`) to also produce the installers for your platform.

### Manual setup

```bash
git clone https://github.com/l2place/FastManager.git
cd FastManager
npm ci
npm run tauri dev      # run the desktop app in development
npm run tauri build    # build installers for the current platform
```

### UI preview without the desktop shell

```bash
# PowerShell
$env:VITE_MOCK="1"; npm run dev
# bash
VITE_MOCK=1 npm run dev
```

This serves the React UI with an in-memory mock backend so you can work on layout, modals and flows in a normal browser.

## Project layout

```text
src-tauri/        Rust backend (engines, SQLite, commands, browser bridge, tests)
src/              React + TypeScript frontend (pages, components, store)
browser-extension Chrome/Edge/Brave + Firefox extensions and native host
docs/             Screenshots and release guide
scripts/          Icon generator, setup bootstrap, dev smoke checks
.github/          CI, release workflow, issue templates
```

## Checks before opening a pull request

```bash
npm run build                                                         # tsc --noEmit && vite build
cargo test --manifest-path src-tauri/Cargo.toml --lib                 # unit tests
cargo test --manifest-path src-tauri/Cargo.toml --test engines -- --test-threads=1
```

The engine tests spin up local HTTP, FTP and BitTorrent peers on `127.0.0.1` and run real downloads against a temporary SQLite database — no internet needed.

Guidelines for a good PR:

- Match the existing style: camelCase JSON between Rust and TypeScript, small focused modules, comments that explain *why*.
- New Rust DTO fields go in both `src-tauri/src/models.rs` and `src/types/index.ts`.
- UI changes: attach a screenshot from the mock preview (`scripts/ui_smoke.py` produces them into `docs/screenshots/`).
- Update `README.md` and `CHANGELOG.md` when behaviour changes.
- Keep the installer build green if you touch `src-tauri/tauri.conf.json` or icons.

## Commit messages

Short imperative summaries are preferred, for example:

```text
torrent: allow existing files when re-adding a torrent
ui: simplify navigation to Home / Downloads / Torrents / Website / Settings
fix: release file handle before renaming on Windows
```

## Reporting bugs and asking for features

Use the issue templates on GitHub. For bugs include the FastManager version, operating system, steps to reproduce and the exact error message. For security issues please follow [SECURITY.md](SECURITY.md) instead of opening a public issue.

## License

By contributing you agree that your contributions are licensed under the [MIT License](LICENSE).
