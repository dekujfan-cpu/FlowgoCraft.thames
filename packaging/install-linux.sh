#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BIN_SRC="$SCRIPT_DIR/flowgorithm-rust"
BIN_DIR="$HOME/.local/bin"
APP_DIR="$HOME/.local/share/applications"

if [ ! -f "$BIN_SRC" ]; then
  echo "Errore: eseguibile flowgorithm-rust non trovato in $SCRIPT_DIR"
  exit 1
fi

mkdir -p "$BIN_DIR" "$APP_DIR"
install -m 755 "$BIN_SRC" "$BIN_DIR/flowgorithm-rust"

cat > "$APP_DIR/flowgorithm-rust.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Flowgorithm Rust
Comment=Editor ed esecutore di diagrammi di flusso (.fprg / .cpp)
Exec=$BIN_DIR/flowgorithm-rust %f
Terminal=false
Categories=Development;Education;
StartupNotify=true
EOF

chmod +x "$APP_DIR/flowgorithm-rust.desktop"
update-desktop-database "$APP_DIR" 2>/dev/null || true

echo "Installazione completata!"
echo "  - Eseguibile: $BIN_DIR/flowgorithm-rust"
echo "  - Collegamento menu applicazioni creato."
echo "Avvia con: $BIN_DIR/flowgorithm-rust"
