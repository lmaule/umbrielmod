#!/usr/bin/env bash
# Build UmbrielMod-<version>-x86_64.AppImage from target/release/umbrielmod.
#
# Bundles GTK 4 and libadwaita with linuxdeploy and its GTK plugin, so the
# AppImage runs on distributions without them. Run from the repo root after
# `cargo build --release`, on the oldest distribution you want to support
# (the release workflow uses Ubuntu 24.04). Needs curl, file and the GTK 4 /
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

# AppImages can't count on FUSE in containers and CI.
export APPIMAGE_EXTRACT_AND_RUN=1
export DEPLOY_GTK_VERSION=4
export PATH="$PWD/$tools:$PATH"
export LDAI_OUTPUT="target/appimage/UmbrielMod-$version-x86_64.AppImage"

"$tools/linuxdeploy" --appdir "$appdir" \
    --desktop-file "$appdir/usr/share/applications/$id.desktop" \
    --icon-file "$appdir/usr/share/icons/hicolor/scalable/apps/$id.svg" \
    --plugin gtk \
    --output appimage

echo "Built $LDAI_OUTPUT"
