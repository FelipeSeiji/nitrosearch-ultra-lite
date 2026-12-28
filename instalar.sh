#!/bin/sh
set -eu
cd "$(dirname "$0")"
dest="$HOME/.local/bin"
apps="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
mkdir -p "$dest" "$apps"
install -m755 nitrosearch-micro "$dest/nitrosearch-micro"
cat > "$apps/nitrosearch-micro.desktop" <<END
[Desktop Entry]
Name=NitroSearch Micro
Comment=Encontrar arquivos e pastas
Type=Application
Exec="$dest/nitrosearch-micro"
Icon=system-search
Terminal=false
Categories=Utility;Filesystem;
END
echo "Instalado em $dest/nitrosearch-micro"
