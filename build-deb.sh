#!/bin/sh
# Builds TinyPSPBackupManager and packs it into a .deb in ./dist
set -eu
cd "$(dirname "$0")"

cargo build --release
BIN=target/release/TinyPSPBackupManager
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n1)
ARCH=$(dpkg --print-architecture)

PKG=$(mktemp -d)
trap 'rm -rf "$PKG"' EXIT
chmod 755 "$PKG"
install -Dm755 "$BIN" "$PKG/usr/bin/tinypspbackupmanager"
install -Dm644 crates/gui/assets/icon-256x256.png \
  "$PKG/usr/share/icons/hicolor/256x256/apps/tinypspbackupmanager.png"
for size in 16x16 32x32 48x48 64x64 128x128 512x512; do
  install -Dm644 "package/icons/$size.png" \
    "$PKG/usr/share/icons/hicolor/$size/apps/tinypspbackupmanager.png"
done
install -Dm644 COPYING "$PKG/usr/share/doc/tinypspbackupmanager/copyright"

mkdir -p "$PKG/usr/share/applications" "$PKG/DEBIAN"
cat > "$PKG/usr/share/applications/tinypspbackupmanager.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=TinyPSPBackupManager
Comment=PSP backup and homebrew manager
Exec=tinypspbackupmanager
Icon=tinypspbackupmanager
Terminal=false
Categories=Game;Utility;
StartupWMClass=tinypspbackupmanager
DESKTOP

# work out which system libraries the program links to
mkdir "$PKG/debian"
touch "$PKG/debian/control"
DEPS=$( (cd "$PKG" && dpkg-shlibdeps -O usr/bin/tinypspbackupmanager 2>/dev/null) | sed -n 's/^shlibs:Depends=//p') || DEPS=""
rm -rf "$PKG/debian"

cat > "$PKG/DEBIAN/control" <<CONTROL
Package: tinypspbackupmanager
Version: $VERSION
Architecture: $ARCH
Maintainer: space-raler <space-raler@users.noreply.github.com>
Depends: ${DEPS:-libc6}
Recommends: libvulkan1, libxkbcommon0, libwayland-client0, mame-tools
Section: games
Priority: optional
Homepage: https://github.com/space-raler
Description: PSP backup and homebrew manager
 Based on code by Manuel Quarneti, modified by space-raler. GPL-3.0-only.
CONTROL

mkdir -p dist
OUT="dist/tinypspbackupmanager_${VERSION}_${ARCH}.deb"
dpkg-deb --root-owner-group --build "$PKG" "$OUT"
echo "Done: $OUT"
