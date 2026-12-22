#!/usr/bin/env sh
# One-command developer setup for FastManager on Linux and macOS.
#
#   sh scripts/setup.sh            install dependencies + type-check/build frontend
#   sh scripts/setup.sh --build    also build installers for this platform
#   sh scripts/setup.sh --dev      start the desktop app in development mode
#
# Prerequisites: Node.js 18+ (22 recommended) and Rust stable via rustup.
# Linux also needs the Tauri system libraries — see CONTRIBUTING.md.
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

BUILD=0
DEV=0
for arg in "$@"; do
  case "$arg" in
    --build|-b) BUILD=1 ;;
    --dev|-d) DEV=1 ;;
    -h|--help)
      sed -n '2,10p' "$0" | sed 's/^# \{0,1\}//'
      exit 0
      ;;
    *)
      echo "Unknown option: $arg (use --build, --dev or --help)" >&2
      exit 1
      ;;
  esac
done

echo ""
echo "  FastManager - developer setup"
echo ""

if ! command -v node >/dev/null 2>&1; then
  echo "  [missing] node is not installed. Install Node.js 18+ (22 recommended): https://nodejs.org" >&2
  exit 1
fi
if [ -f "$HOME/.cargo/env" ]; then
  # shellcheck disable=SC1091
  . "$HOME/.cargo/env"
fi
if ! command -v cargo >/dev/null 2>&1; then
  echo "  [missing] cargo is not installed. Install Rust via https://rustup.rs and reopen the terminal." >&2
  exit 1
fi

echo "  node    : $(node --version)"
echo "  npm     : $(npm --version)"
echo "  rustc   : $(rustc -V)"
echo ""

if [ -f package-lock.json ]; then
  echo "  Installing frontend dependencies (npm ci)…"
  npm ci --no-audit --no-fund
else
  echo "  Installing frontend dependencies (npm install)…"
  npm install --no-audit --no-fund
fi

echo "  Type-checking and building frontend (npm run build)…"
npm run build
echo ""
echo "  Frontend ready."

if [ "$BUILD" = "1" ]; then
  echo "  Building installers (npm run tauri build) — first build compiles Rust release…"
  npm run tauri build
  echo ""
  echo "  Bundles:"
  find src-tauri/target/release/bundle -maxdepth 2 -type f \( -name '*.deb' -o -name '*.rpm' -o -name '*.AppImage' -o -name '*.dmg' \) 2>/dev/null | sed 's/^/    /' || true
elif [ "$DEV" = "1" ]; then
  echo "  Starting FastManager in development mode…"
  npm run tauri dev
else
  echo "  Next steps:"
  echo "    npm run tauri dev          run the desktop app in development"
  echo "    npm run tauri build        build installers for this platform"
  echo "    sh scripts/setup.sh --build    setup + build installers in one go"
fi
