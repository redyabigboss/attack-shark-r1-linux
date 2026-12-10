#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
out="$root/dist"
appdir="$out/AttackSharkR1Linux.AppDir"
tools="$root/.tools"

mkdir -p "$out" "$tools"

cargo build --release --manifest-path "$root/Cargo.toml" --bin attack-shark-r1-linux
cargo build --release --manifest-path "$root/Cargo.toml" --bin asr1

if [ ! -x "$tools/appimagetool" ]; then
  curl -fsSL -o "$tools/appimagetool" \
    https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage
  chmod +x "$tools/appimagetool"
fi

rm -rf "$appdir"
mkdir -p "$appdir/usr/bin" "$appdir/usr/share/applications" \
  "$appdir/usr/share/icons/hicolor/256x256/apps" \
  "$appdir/usr/lib/udev/rules.d"

cp "$root/target/release/attack-shark-r1-linux" "$appdir/usr/bin/attack-shark-r1-linux"
cp "$root/target/release/asr1" "$appdir/usr/bin/asr1"
cp "$root/udev/99-attack-shark-r1-linux.rules" "$appdir/usr/lib/udev/rules.d/99-attack-shark-r1-linux.rules"

cat > "$appdir/attack-shark-r1-linux.desktop" <<'DESKTOP'
[Desktop Entry]
Type=Application
Name=Attack Shark R1 Linux
Name[ru]=Attack Shark R1 Linux
Comment=Configurator for the Attack Shark R1 mouse
Comment[ru]=Настройка мыши Attack Shark R1
Exec=attack-shark-r1-linux
Icon=attack-shark-r1-linux
Terminal=false
Categories=Settings;HardwareSettings;
DESKTOP
cp "$appdir/attack-shark-r1-linux.desktop" "$appdir/usr/share/applications/attack-shark-r1-linux.desktop"

icon="$root/packaging/attack-shark-r1-linux.png"
if [ -f "$icon" ]; then
  cp "$icon" "$appdir/attack-shark-r1-linux.png"
  cp "$icon" "$appdir/usr/share/icons/hicolor/256x256/apps/attack-shark-r1-linux.png"
fi

cat > "$appdir/AppRun" <<'APPRUN'
#!/usr/bin/env bash
here="$(dirname "$(readlink -f "${0}")")"
export APPDIR="$here"
exec "$here/usr/bin/attack-shark-r1-linux" "$@"
APPRUN
chmod +x "$appdir/AppRun"

ARCH=x86_64 "$tools/appimagetool" --no-appstream "$appdir" "$out/AttackSharkR1Linux-x86_64.AppImage"
(cd "$out" && sha256sum AttackSharkR1Linux-x86_64.AppImage > SHA256SUMS)
echo "built: $out/AttackSharkR1Linux-x86_64.AppImage"
