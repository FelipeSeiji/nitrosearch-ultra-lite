#!/bin/sh
set -eu
cd "$(dirname "$0")"
dest="$HOME/.local/bin"
apps="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
mkdir -p "$dest" "$apps"
install -m755 nitrosearch-ultra-lite "$dest/nitrosearch-ultra-lite"
cat > "$apps/nitrosearch-ultra-lite.desktop" <<END
[Desktop Entry]
Name=NitroSearch Ultra Lite
Comment=Encontrar arquivos e pastas
Type=Application
Exec="$dest/nitrosearch-ultra-lite"
Icon=system-search
Terminal=false
Categories=Utility;Filesystem;
END
echo "Instalado em $dest/nitrosearch-ultra-lite"
# Retira somente o binário conhecido da versão 0.2.0 e seu atalho.
old="$dest/nitrosearch-micro"
entry="$apps/nitrosearch-micro.desktop"
if [ -f "$old" ] && [ -f "$entry" ] &&
   grep -Fxq "Exec=\"$old\"" "$entry" &&
   [ "$(sha256sum < "$old" | cut -d' ' -f1)" = fda4d4d43c13eb94c2b11e1af0bd3324d241fdbb384b1be1734820bcef8daf4d ]; then
    rm -- "$entry" "$old"
fi
