#!/usr/bin/env bash
# Builds Consortium.app (Apple Silicon + Intel) and packs it into a .dmg and .zip.
# Usage: scripts/package-mac.sh            -> dist/Consortium-v001-mac.dmg
#
# Releases are numbered v001, v002, … To make the next one, raise the first
# number of `version` in Cargo.toml (build 2 is "2.0.0"), then run this and
# tag the release v002.
set -euo pipefail

cd "$(dirname "$0")/.."
BUILD=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2 | cut -d. -f1)
VERSION=$(printf 'v%03d' "$BUILD")
OUT=dist
APP="$OUT/Consortium.app"

echo "Building Consortium $VERSION…"
cargo build --release --target aarch64-apple-darwin
cargo build --release --target x86_64-apple-darwin

rm -rf "$OUT"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
lipo -create \
  target/aarch64-apple-darwin/release/consortium \
  target/x86_64-apple-darwin/release/consortium \
  -output "$APP/Contents/MacOS/Consortium"

# App icon from the 1024px PNG.
ICONSET="$OUT/AppIcon.iconset"
mkdir -p "$ICONSET"
for size in 16 32 128 256 512; do
  sips -z $size $size assets/icon.png --out "$ICONSET/icon_${size}x${size}.png" >/dev/null
  sips -z $((size * 2)) $((size * 2)) assets/icon.png --out "$ICONSET/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/AppIcon.icns"
rm -rf "$ICONSET"

cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Consortium</string>
  <key>CFBundleDisplayName</key><string>Consortium</string>
  <key>CFBundleIdentifier</key><string>com.bazsec.Consortium</string>
  <key>CFBundleVersion</key><string>$BUILD</string>
  <key>CFBundleShortVersionString</key><string>$BUILD</string>
  <key>CFBundleExecutable</key><string>Consortium</string>
  <key>CFBundleIconFile</key><string>AppIcon</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.productivity</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSHumanReadableCopyright</key><string>© bazsec</string>
</dict>
</plist>
PLIST

# Ad-hoc signature (no Apple Developer ID): runs locally; a downloaded copy
# needs "Open Anyway" once in System Settings → Privacy & Security.
codesign --force --deep --sign - "$APP"

DMG_SRC="$OUT/dmg"
mkdir -p "$DMG_SRC"
cp -R "$APP" "$DMG_SRC/"
ln -s /Applications "$DMG_SRC/Applications"
hdiutil create -volname "Consortium" -srcfolder "$DMG_SRC" -ov -format UDZO "$OUT/Consortium-$VERSION-mac.dmg" >/dev/null
rm -rf "$DMG_SRC"
ditto -c -k --keepParent "$APP" "$OUT/Consortium-$VERSION-mac.zip"

echo "Done:"
ls -lh "$OUT"/*.dmg "$OUT"/*.zip
