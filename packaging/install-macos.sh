#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BIN_SRC="$SCRIPT_DIR/flowgorithm-rust"
ICON_SRC="$SCRIPT_DIR/icon.png"

BIN_DIR="$HOME/.local/bin"
APP_BUNDLE="$HOME/Applications/Flowgorithm Rust.app"
APP_MACOS="$APP_BUNDLE/Contents/MacOS"
APP_RES="$APP_BUNDLE/Contents/Resources"

if [ ! -f "$BIN_SRC" ]; then
  echo "Errore: eseguibile flowgorithm-rust non trovato in $SCRIPT_DIR"
  exit 1
fi

mkdir -p "$BIN_DIR" "$APP_MACOS" "$APP_RES"
install -m 755 "$BIN_SRC" "$BIN_DIR/flowgorithm-rust"
install -m 755 "$BIN_SRC" "$APP_MACOS/flowgorithm-rust"

# Converte icon.png in icon.icns se sips/iconutil sono disponibili su macOS
ICON_KEY=""
if [ -f "$ICON_SRC" ] && command -v sips >/dev/null 2>&1 && command -v iconutil >/dev/null 2>&1; then
  ICONSET="$(mktemp -d)/flowgorithm-rust.iconset"
  mkdir -p "$ICONSET"
  for sz in 16 32 64 128 256 512; do
    sips -z "$sz" "$sz" "$ICON_SRC" --out "$ICONSET/icon_${sz}x${sz}.png" >/dev/null 2>&1 || true
  done
  if iconutil -c icns "$ICONSET" -o "$APP_RES/AppIcon.icns" >/dev/null 2>&1; then
    ICON_KEY="  <key>CFBundleIconFile</key>
  <string>AppIcon</string>"
  fi
  rm -rf "$(dirname "$ICONSET")"
fi

cat > "$APP_BUNDLE/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key>
  <string>Flowgorithm Rust</string>
  <key>CFBundleDisplayName</key>
  <string>Flowgorithm Rust</string>
  <key>CFBundleIdentifier</key>
  <string>io.github.nicsolas.flowgorithm-rust</string>
  <key>CFBundleVersion</key>
  <string>0.3.0</string>
  <key>CFBundleShortVersionString</key>
  <string>0.3.0</string>
  <key>CFBundleExecutable</key>
  <string>flowgorithm-rust</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>NSHighResolutionCapable</key>
  <true/>
$ICON_KEY
  <key>CFBundleDocumentTypes</key>
  <array>
    <dict>
      <key>CFBundleTypeExtensions</key>
      <array>
        <string>fprg</string>
      </array>
      <key>CFBundleTypeName</key>
      <string>Diagramma Flowgorithm</string>
      <key>CFBundleTypeRole</key>
      <string>Editor</string>
    </dict>
  </array>
</dict>
</plist>
EOF

# Rimuove l'attributo di quarantena se presente sull'app scaricata da GitHub
xattr -dr com.apple.quarantine "$APP_BUNDLE" "$BIN_DIR/flowgorithm-rust" 2>/dev/null || true

echo ""
echo "Installazione completata!"
echo "  - App macOS:   $APP_BUNDLE"
echo "  - Eseguibile:  $BIN_DIR/flowgorithm-rust"
echo ""
echo "Puoi aprire Flowgorithm Rust da ~/Applications (o Spotlight) oppure da terminale."
echo "Per avviare in Modalità Verifica: \"$BIN_DIR/flowgorithm-rust\" --exam"
