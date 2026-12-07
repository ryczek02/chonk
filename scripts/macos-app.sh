#!/bin/sh
# Wrap a chonk binary into chonk.app and zip it.
# Usage: scripts/macos-app.sh <binary> <version> <out.zip>
set -eu
BIN=$1
VERSION=$2
OUT=$3

WORK=$(mktemp -d)
APP="$WORK/chonk.app"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/chonk"

ICONSET="$WORK/chonk.iconset"
mkdir "$ICONSET"
for s in 16 32 128 256; do
  sips -z $s $s assets/icon.png --out "$ICONSET/icon_${s}x${s}.png" >/dev/null
  d=$((s * 2))
  sips -z $d $d assets/icon.png --out "$ICONSET/icon_${s}x${s}@2x.png" >/dev/null
done
cp assets/icon.png "$ICONSET/icon_512x512.png"
iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/chonk.icns"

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
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>CFBundleVersion</key><string>$VERSION</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST

codesign --force --deep --sign - "$APP"
ditto -c -k --keepParent "$APP" "$OUT"
rm -rf "$WORK"
