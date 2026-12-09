#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BIN_SRC="$SCRIPT_DIR/flowgorithm-rust"
ICON_SRC="$SCRIPT_DIR/icon.png"
DESKTOP_SRC="$SCRIPT_DIR/flowgorithm-rust.desktop"

BIN_DIR="$HOME/.local/bin"
APP_DIR="$HOME/.local/share/applications"
ICON_DIR="$HOME/.local/share/icons/hicolor/256x256/apps"
MIME_DIR="$HOME/.local/share/mime/packages"

if [ ! -f "$BIN_SRC" ]; then
  echo "Errore: eseguibile flowgorithm-rust non trovato in $SCRIPT_DIR"
  exit 1
fi

mkdir -p "$BIN_DIR" "$APP_DIR" "$ICON_DIR" "$MIME_DIR"
install -m 755 "$BIN_SRC" "$BIN_DIR/flowgorithm-rust"

if [ -f "$ICON_SRC" ]; then
  install -m 644 "$ICON_SRC" "$ICON_DIR/flowgorithm-rust.png"
fi

# Installa il file .desktop con il percorso assoluto dell'eseguibile
if [ -f "$DESKTOP_SRC" ]; then
  sed "s|__EXEC_PATH__|$BIN_DIR/flowgorithm-rust|g" "$DESKTOP_SRC" > "$APP_DIR/flowgorithm-rust.desktop"
else
  cat > "$APP_DIR/flowgorithm-rust.desktop" <<EOF
[Desktop Entry]
Version=1.0
Type=Application
Name=Flowgorithm Rust
Comment=Editor ed esecutore di diagrammi di flusso (.fprg / .cpp)
Exec=$BIN_DIR/flowgorithm-rust %f
Icon=flowgorithm-rust
Terminal=false
Categories=Development;Education;IDE;
MimeType=application/x-flowgorithm;
StartupNotify=true
EOF
fi
chmod +x "$APP_DIR/flowgorithm-rust.desktop"

# Copia il collegamento anche sulla Scrivania / Desktop se presente
for DESK in "$HOME/Scrivania" "$HOME/Desktop"; do
  if [ -d "$DESK" ]; then
    cp "$APP_DIR/flowgorithm-rust.desktop" "$DESK/flowgorithm-rust.desktop"
    chmod +x "$DESK/flowgorithm-rust.desktop"
    break
  fi
done

# Associazione file .fprg
cat > "$MIME_DIR/flowgorithm-rust.xml" <<'EOF'
<?xml version="1.0" encoding="UTF-8"?>
<mime-info xmlns="http://www.freedesktop.org/standards/shared-mime-info">
  <mime-type type="application/x-flowgorithm">
    <comment>Diagramma Flowgorithm</comment>
    <glob pattern="*.fprg"/>
    <icon name="flowgorithm-rust"/>
  </mime-type>
</mime-info>
EOF

update-desktop-database "$APP_DIR" 2>/dev/null || true
update-mime-database "$HOME/.local/share/mime" 2>/dev/null || true
gtk-update-icon-cache -f -t "$HOME/.local/share/icons/hicolor" 2>/dev/null || true

echo ""
echo "Installazione completata!"
echo "  - Eseguibile: $BIN_DIR/flowgorithm-rust"
echo "  - Icona:      $ICON_DIR/flowgorithm-rust.png"
echo "  - Launcher:   $APP_DIR/flowgorithm-rust.desktop"
echo "  - File .fprg associati a Flowgorithm Rust."
echo ""
echo "Puoi avviare Flowgorithm Rust dal menu applicazioni o con: $BIN_DIR/flowgorithm-rust"
