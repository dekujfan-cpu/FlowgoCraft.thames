#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BIN_SRC="$SCRIPT_DIR/flowgocraft"
ICON_SRC="$SCRIPT_DIR/icon.png"
DESKTOP_SRC="$SCRIPT_DIR/flowgocraft.desktop"

BIN_DIR="$HOME/.local/bin"
APP_DIR="$HOME/.local/share/applications"
ICON_DIR="$HOME/.local/share/icons/hicolor/256x256/apps"
PIXMAPS_DIR="$HOME/.local/share/pixmaps"
MIME_DIR="$HOME/.local/share/mime/packages"
ICON_DEST="$ICON_DIR/flowgocraft.png"

if [ ! -f "$BIN_SRC" ]; then
  echo "Errore: eseguibile flowgocraft non trovato in $SCRIPT_DIR"
  exit 1
fi

mkdir -p "$BIN_DIR" "$APP_DIR" "$ICON_DIR" "$PIXMAPS_DIR" "$MIME_DIR"
install -m 755 "$BIN_SRC" "$BIN_DIR/flowgocraft"

if [ -f "$ICON_SRC" ]; then
  install -m 644 "$ICON_SRC" "$ICON_DEST"
  install -m 644 "$ICON_SRC" "$PIXMAPS_DIR/flowgocraft.png"
fi

# Installa il file .desktop con percorsi assoluti di eseguibile e icona (visibile subito su GNOME/KDE/Wayland)
if [ -f "$DESKTOP_SRC" ]; then
  sed \
    -e "s|__EXEC_PATH__|$BIN_DIR/flowgocraft|g" \
    -e "s|__ICON_PATH__|$ICON_DEST|g" \
    "$DESKTOP_SRC" > "$APP_DIR/flowgocraft.desktop"
else
  cat > "$APP_DIR/flowgocraft.desktop" <<EOF
[Desktop Entry]
Version=1.0
Type=Application
Name=FlowgoCraft
Comment=Editor ed esecutore di diagrammi di flusso (.fprg / .cpp)
Exec=$BIN_DIR/flowgocraft %f
Icon=$ICON_DEST
Terminal=false
Categories=Development;Education;IDE;
MimeType=application/x-flowgorithm;
StartupNotify=true
StartupWMClass=flowgocraft
EOF
fi
chmod +x "$APP_DIR/flowgocraft.desktop"

# Copia il collegamento anche sulla Scrivania / Desktop se presente e abilitalo su GNOME
for DESK in "$HOME/Scrivania" "$HOME/Desktop"; do
  if [ -d "$DESK" ]; then
    cp "$APP_DIR/flowgocraft.desktop" "$DESK/flowgocraft.desktop"
    chmod +x "$DESK/flowgocraft.desktop"
    gio set "$DESK/flowgocraft.desktop" metadata::trusted true 2>/dev/null || true
    break
  fi
done

# Associazione file .fprg
cat > "$MIME_DIR/flowgocraft.xml" <<'EOF'
<?xml version="1.0" encoding="UTF-8"?>
<mime-info xmlns="http://www.freedesktop.org/standards/shared-mime-info">
  <mime-type type="application/x-flowgorithm">
    <comment>Diagramma Flowgorithm</comment>
    <glob pattern="*.fprg"/>
    <icon name="flowgocraft"/>
  </mime-type>
</mime-info>
EOF

update-desktop-database "$APP_DIR" 2>/dev/null || true
update-mime-database "$HOME/.local/share/mime" 2>/dev/null || true
gtk-update-icon-cache -f -t "$HOME/.local/share/icons/hicolor" 2>/dev/null || true

echo ""
echo "Installazione completata!"
echo "  - Eseguibile: $BIN_DIR/flowgocraft"
echo "  - Icona:      $ICON_DEST"
echo "  - Launcher:   $APP_DIR/flowgocraft.desktop"
echo "  - File .fprg associati a FlowgoCraft."
echo ""
echo "Puoi avviare FlowgoCraft dal menu applicazioni o con: $BIN_DIR/flowgocraft"
echo "Per avviare in Modalità Verifica: $BIN_DIR/flowgocraft --exam"
