#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
out="$root/dist"
appdir="$out/AttackSharkR1.AppDir"
tools="$root/.tools"

mkdir -p "$out" "$tools"

cargo build --release --manifest-path "$root/Cargo.toml" --bin attackshark-r1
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

cp "$root/target/release/attackshark-r1" "$appdir/usr/bin/attackshark-r1"
cp "$root/target/release/asr1" "$appdir/usr/bin/asr1"
cp "$root/udev/99-attackshark-r1.rules" "$appdir/usr/lib/udev/rules.d/99-attackshark-r1.rules"

cat > "$appdir/attackshark-r1.desktop" <<'DESKTOP'
[Desktop Entry]
Type=Application
Name=Attack Shark R1
Name[ru]=Attack Shark R1
Comment=Configurator for the Attack Shark R1 mouse
Comment[ru]=Настройка мыши Attack Shark R1
Exec=attackshark-r1
Icon=attackshark-r1
Terminal=false
Categories=Settings;HardwareSettings;
DESKTOP
cp "$appdir/attackshark-r1.desktop" "$appdir/usr/share/applications/attackshark-r1.desktop"

icon="$root/packaging/attackshark-r1.png"
if [ -f "$icon" ]; then
  cp "$icon" "$appdir/attackshark-r1.png"
  cp "$icon" "$appdir/usr/share/icons/hicolor/256x256/apps/attackshark-r1.png"
fi

cat > "$appdir/AppRun" <<'APPRUN'
#!/usr/bin/env bash
here="$(dirname "$(readlink -f "${0}")")"
export APPDIR="$here"
exec "$here/usr/bin/attackshark-r1" "$@"
APPRUN
chmod +x "$appdir/AppRun"

ARCH=x86_64 "$tools/appimagetool" --no-appstream "$appdir" "$out/AttackSharkR1-x86_64.AppImage"
echo "built: $out/AttackSharkR1-x86_64.AppImage"
