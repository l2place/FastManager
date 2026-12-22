#!/usr/bin/env sh
# Installs the FastManager native messaging host for Chromium-family browsers and Firefox on Linux/macOS.
# Usage: ./install-unix.sh [API_TOKEN] [BRIDGE_URL]
set -eu

HOST_NAME="com.fastmanager.bridge"
CHROME_EXT_ID="pepkijaknnhboebbcehcmkjenjpdnnja"
FIREFOX_EXT_ID="fastmanager-bridge@fastmanager.desktop"
SRC_DIR="$(cd "$(dirname "$0")" && pwd)"
TOKEN="${1:-}"
BRIDGE_URL="${2:-http://127.0.0.1:17777}"
PYTHON_BIN="$(command -v python3 || command -v python || true)"
if [ -z "$PYTHON_BIN" ]; then
  echo "python3 is required for the native messaging host" >&2
  exit 1
fi

if [ "$(uname -s)" = "Darwin" ]; then
  INSTALL_DIR="$HOME/Library/Application Support/FastManager/native-host"
  CHROME_DIRS="$HOME/Library/Application Support/Google/Chrome/NativeMessagingHosts
$HOME/Library/Application Support/Microsoft Edge/NativeMessagingHosts
$HOME/Library/Application Support/BraveSoftware/Brave-Browser/NativeMessagingHosts
$HOME/Library/Application Support/Chromium/NativeMessagingHosts"
  FF_DIR="$HOME/Library/Application Support/Mozilla/NativeMessagingHosts"
else
  INSTALL_DIR="$HOME/.local/share/fastmanager/native-host"
  CHROME_DIRS="$HOME/.config/google-chrome/NativeMessagingHosts
$HOME/.config/microsoft-edge/NativeMessagingHosts
$HOME/.config/BraveSoftware/Brave-Browser/NativeMessagingHosts
$HOME/.config/chromium/NativeMessagingHosts"
  FF_DIR="$HOME/.mozilla/native-messaging-hosts"
fi

mkdir -p "$INSTALL_DIR"
cp "$SRC_DIR/fastmanager_nm.py" "$INSTALL_DIR/fastmanager_nm.py"

CONFIG="$INSTALL_DIR/config.json"
if [ -n "$TOKEN" ]; then
  printf '{"url":"%s","token":"%s"}\n' "$BRIDGE_URL" "$TOKEN" > "$CONFIG"
elif [ ! -f "$CONFIG" ]; then
  printf '{"url":"%s","token":""}\n' "$BRIDGE_URL" > "$CONFIG"
  echo "Created $CONFIG — paste your FastManager API token into it."
fi

LAUNCHER="$INSTALL_DIR/$HOST_NAME.sh"
printf '#!/bin/sh\nexec "%s" "%s/fastmanager_nm.py" "$@"\n' "$PYTHON_BIN" "$INSTALL_DIR" > "$LAUNCHER"
chmod +x "$LAUNCHER" "$INSTALL_DIR/fastmanager_nm.py"

CHROME_MANIFEST="$INSTALL_DIR/$HOST_NAME.chrome.json"
cat > "$CHROME_MANIFEST" <<EOF
{
  "name": "$HOST_NAME",
  "description": "FastManager native messaging bridge",
  "path": "$LAUNCHER",
  "type": "stdio",
  "allowed_origins": ["chrome-extension://$CHROME_EXT_ID/"]
}
EOF

echo "$CHROME_DIRS" | while IFS= read -r dir; do
  [ -n "$dir" ] || continue
  if [ -d "$(dirname "$dir")" ] || [ "$(uname -s)" != "Darwin" ]; then
    mkdir -p "$dir"
    cp "$CHROME_MANIFEST" "$dir/$HOST_NAME.json"
  fi
done

mkdir -p "$FF_DIR"
cat > "$FF_DIR/$HOST_NAME.json" <<EOF
{
  "name": "$HOST_NAME",
  "description": "FastManager native messaging bridge",
  "path": "$LAUNCHER",
  "type": "stdio",
  "allowed_extensions": ["$FIREFOX_EXT_ID"]
}
EOF

echo "FastManager native messaging host installed in $INSTALL_DIR"
echo "Chrome extension ID: $CHROME_EXT_ID"
