#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
root="$work/CopyGlow.AppDir"
mkdir -p "$root/usr/bin" artifacts
libs=(gtk+-3.0 ayatana-appindicator3-0.1 x11 xfixes xext xrandr cairo-xlib pangocairo)
cc -std=c11 -Wall -Wextra -Werror -O2 linux/feedback.c linux/settings.c \
  -o "$root/usr/bin/copyglow" $(pkg-config --cflags --libs "${libs[@]}") -lm
install -Dm644 linux/copyglow.png "$root/usr/share/icons/hicolor/512x512/apps/copyglow.png"
for icon in linux/icons/*/copyglow.png; do
  size=$(basename "$(dirname "$icon")")
  install -Dm644 "$icon" "$root/usr/share/icons/hicolor/${size}x${size}/apps/copyglow.png"
done
id=com.eazedyu.copyglow
install -Dm644 "linux/$id.desktop" "$root/usr/share/applications/$id.desktop"
install -Dm644 "linux/$id.appdata.xml" "$root/usr/share/metainfo/$id.appdata.xml"
install -Dm644 LICENSE "$root/usr/share/doc/copyglow/copyright"
mkdir "$root/DEBIAN"
cat > "$root/DEBIAN/control" <<EOF
Package: copyglow
Version: $(tr -d '\r\n' < VERSION)
Architecture: amd64
Section: utils
Priority: optional
Maintainer: Eazed-Yu <Eazed-Yu@users.noreply.github.com>
Depends: libgtk-3-0, libayatana-appindicator3-1, libx11-6, libxext6, libxfixes3, libxrandr2, libcairo2, libpangocairo-1.0-0
Description: Lightweight clipboard feedback for X11
EOF
dpkg-deb --root-owner-group --build "$root" artifacts/CopyGlow-amd64.deb
dpkg-deb --info artifacts/CopyGlow-amd64.deb
if [[ -n "${APPIMAGETOOL:-}" ]]; then
  mv "$root/DEBIAN" "$work/control"
  cp "linux/$id.desktop" linux/copyglow.png "$root/"
  cat > "$root/AppRun" <<'EOF'
#!/bin/sh
export XDG_DATA_DIRS="$APPDIR/usr/share:${XDG_DATA_DIRS:-/usr/local/share:/usr/share}"
exec "$APPDIR/usr/bin/copyglow" "$@"
EOF
  chmod +x "$root/AppRun"
  ARCH=x86_64 "$APPIMAGETOOL" --appimage-extract-and-run "$root" artifacts/CopyGlow-x86_64.AppImage
fi
