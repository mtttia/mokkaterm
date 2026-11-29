#!/usr/bin/env bash
# Package MokkaTerm for macOS: MokkaTerm.app, a drag-to-Applications DMG and a ZIP.
# The app is NOT code signed or notarized.
#
# Usage: scripts/package-macos.sh <version> [path/to/mokkaterm-binary]
# Output (in ./dist): MokkaTerm-<version>-macos-arm64.{dmg,zip} and a .sha256 file.
set -euo pipefail

VERSION="${1:?usage: package-macos.sh <version> [binary]}"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
BINARY="${2:-$ROOT/target/release/mokkaterm}"
ICON_SOURCE="$ROOT/assets/logo/mokkaterm-icon.png"
BUNDLE_ID="io.github.mtttia.mokkaterm"
NAME="MokkaTerm"
ARTIFACT="$NAME-$VERSION-macos-arm64"

DIST="$ROOT/dist"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
APP="$WORK/$NAME.app"

[ -x "$BINARY" ] || { echo "binary not found: $BINARY" >&2; exit 1; }
rm -rf "$DIST"
mkdir -p "$DIST" "$APP/Contents/MacOS" "$APP/Contents/Resources"

cp "$BINARY" "$APP/Contents/MacOS/mokkaterm"

# App icon: build an .icns from the 1024x1024 PNG.
ICONSET="$WORK/$NAME.iconset"
mkdir -p "$ICONSET"
for size in 16 32 128 256 512; do
  sips -z "$size" "$size" "$ICON_SOURCE" --out "$ICONSET/icon_${size}x${size}.png" >/dev/null
  sips -z "$((size * 2))" "$((size * 2))" "$ICON_SOURCE" --out "$ICONSET/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/$NAME.icns"

cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>$NAME</string>
  <key>CFBundleDisplayName</key><string>$NAME</string>
  <key>CFBundleIdentifier</key><string>$BUNDLE_ID</string>
  <key>CFBundleExecutable</key><string>mokkaterm</string>
  <key>CFBundleIconFile</key><string>$NAME</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>CFBundleVersion</key><string>$VERSION</string>
  <key>LSMinimumSystemVersion</key><string>13.0</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.developer-tools</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSSupportsAutomaticGraphicsSwitching</key><true/>
</dict>
</plist>
PLIST
plutil -lint "$APP/Contents/Info.plist" >/dev/null

# DMG with an Applications shortcut for drag-and-drop installation.
STAGE="$WORK/dmg"
mkdir -p "$STAGE"
cp -R "$APP" "$STAGE/"
ln -s /Applications "$STAGE/Applications"
hdiutil create -quiet -volname "$NAME $VERSION" -srcfolder "$STAGE" -ov -format UDZO "$DIST/$ARTIFACT.dmg"

# ZIP of the bare app (ditto keeps the bundle structure and attributes).
ditto -c -k --norsrc --keepParent "$APP" "$DIST/$ARTIFACT.zip"

(cd "$DIST" && shasum -a 256 "$ARTIFACT.dmg" "$ARTIFACT.zip" > "$ARTIFACT.sha256")
ls -lh "$DIST"
