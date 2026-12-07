#!/bin/sh
# Wrap a chonk binary into chonk.app, then zip it or copy it to a folder.
# Usage: scripts/macos-app.sh <binary> <version> <out.zip | folder>
#
# The icon is assets/chonk.icon, made with Icon Composer. actool from Xcode 26
# or newer turns it into Assets.car (Liquid Glass icon for macOS 26+) and
# chonk.icns (for older macOS). Without such an actool the script builds a
# plain chonk.icns from assets/icon.png.
set -eu
BIN=$1
VERSION=$2
OUT=$3

WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
APP="$WORK/chonk.app"
RES="$APP/Contents/Resources"
mkdir -p "$APP/Contents/MacOS" "$RES"
cp "$BIN" "$APP/Contents/MacOS/chonk"

if xcrun actool assets/chonk.icon --compile "$RES" --app-icon chonk \
  --platform macosx --minimum-deployment-target 11.0 \
  --output-partial-info-plist "$WORK/icon.plist" >"$WORK/actool.log" 2>&1 &&
  [ -f "$RES/Assets.car" ]; then
  echo "Icon: Liquid Glass (Assets.car) + chonk.icns"
else
  echo "Icon: actool could not compile assets/chonk.icon, using assets/icon.png"
  cat "$WORK/actool.log"
  ICONSET="$WORK/chonk.iconset"
  mkdir "$ICONSET"
  for s in 16 32 128 256; do
    sips -z $s $s assets/icon.png --out "$ICONSET/icon_${s}x${s}.png" >/dev/null
    d=$((s * 2))
    sips -z $d $d assets/icon.png --out "$ICONSET/icon_${s}x${s}@2x.png" >/dev/null
  done
  cp assets/icon.png "$ICONSET/icon_512x512.png"
  iconutil -c icns "$ICONSET" -o "$RES/chonk.icns"
fi

cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>chonk</string>
  <key>CFBundleDisplayName</key><string>chonk</string>
  <key>CFBundleIdentifier</key><string>io.github.ryczek02.chonk</string>
  <key>CFBundleExecutable</key><string>chonk</string>
  <key>CFBundleIconFile</key><string>chonk</string>
  <key>CFBundleIconName</key><string>chonk</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>CFBundleVersion</key><string>$VERSION</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.utilities</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST

codesign --force --deep --sign - "$APP"
case "$OUT" in
  *.zip) ditto -c -k --keepParent "$APP" "$OUT" ;;
  *) mkdir -p "$OUT" && rm -rf "$OUT/chonk.app" && ditto "$APP" "$OUT/chonk.app" ;;
esac
