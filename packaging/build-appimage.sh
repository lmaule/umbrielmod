#!/usr/bin/env bash
# Build UmbrielMod-<version>-x86_64.AppImage from target/release/umbrielmod.
#
# Bundles GTK 4 and libadwaita with linuxdeploy and its GTK plugin, so the
# AppImage runs on distributions without them. Run from the repo root after
# `cargo build --release`, on the oldest distribution you want to support
# (the release workflow uses Ubuntu 24.04). Needs curl, file, rsvg-convert and the GTK 4 /
# libadwaita development packages.
set -euo pipefail

version="$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)"
tools="${TOOLS_DIR:-target/appimage-tools}"
appdir="target/appimage/AppDir"
id="io.github.lmaule.UmbrielMod"

mkdir -p "$tools"
fetch() {
    [ -x "$tools/$1" ] || { curl -fsSL -o "$tools/$1" "$2"; chmod +x "$tools/$1"; }
}
fetch linuxdeploy https://github.com/linuxdeploy/linuxdeploy/releases/download/continuous/linuxdeploy-x86_64.AppImage
fetch linuxdeploy-plugin-gtk.sh https://raw.githubusercontent.com/linuxdeploy/linuxdeploy-plugin-gtk/master/linuxdeploy-plugin-gtk.sh

rm -rf "$appdir"
install -Dm755 target/release/umbrielmod "$appdir/usr/bin/umbrielmod"
install -Dm644 "data/$id.desktop" "$appdir/usr/share/applications/$id.desktop"
install -Dm644 "data/$id.metainfo.xml" "$appdir/usr/share/metainfo/$id.appdata.xml"
install -Dm644 "data/icons/$id.svg" "$appdir/usr/share/icons/hicolor/scalable/apps/$id.svg"
# appimagetool wants a PNG at the top of the AppDir for .DirIcon.
png="$appdir/usr/share/icons/hicolor/256x256/apps/$id.png"
mkdir -p "$(dirname "$png")"
rsvg-convert -w 256 -h 256 -o "$png" "data/icons/$id.svg"

# AppImages can't count on FUSE in containers and CI.
export APPIMAGE_EXTRACT_AND_RUN=1
export DEPLOY_GTK_VERSION=4
export PATH="$PWD/$tools:$PATH"
# The metadata is validated offline earlier in CI; appimagetool's own check
# fetches screenshot URLs, which fail until they exist on main.
export LDAI_NO_APPSTREAM=1
export LDAI_OUTPUT="target/appimage/UmbrielMod-$version-x86_64.AppImage"

"$tools/linuxdeploy" --appdir "$appdir" \
    --desktop-file "$appdir/usr/share/applications/$id.desktop" \
    --icon-file "$png" \
    --plugin gtk

# The GTK plugin's launcher forces GTK_THEME=Adwaita, GTK's own theme, which
# overrides libadwaita's stylesheet and the Noctalia palette (stock grey and
# blue). libadwaita apps must not have GTK_THEME set, so drop that line.
hook="$appdir/apprun-hooks/linuxdeploy-plugin-gtk.sh"
grep -q '^export GTK_THEME=' "$hook"
sed -i '/^export GTK_THEME=/d' "$hook"
! grep -q 'GTK_THEME=' "$hook" || grep 'GTK_THEME=' "$hook"

"$tools/linuxdeploy" --appdir "$appdir" --output appimage

echo "Built $LDAI_OUTPUT"
