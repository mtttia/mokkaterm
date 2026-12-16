#!/usr/bin/env bash
# Package MokkaTerm for macOS: MokkaTerm.app, a drag-to-Applications DMG and a ZIP.
# The app is signed ad hoc only (no developer identity): it is NOT notarized.
#
# The DMG opens as an installer window (background, icons in place, volume icon) when
# `dmgbuild` is installed (`pip install dmgbuild`); without it a plain DMG with an
# Applications shortcut is made instead.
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

# Seal the bundle (Info.plist, icon) under the bundle identifier. Ad hoc: there is no
# developer certificate, but a consistent signature lets macOS tie notifications and
# permissions to this app instead of to a hash of the executable.
codesign --force --deep --sign - --identifier "$BUNDLE_ID" "$APP"
codesign --verify --deep --strict "$APP"

# DMG: an installer window with the app and an Applications shortcut to drag it to.
DMG="$DIST/$ARTIFACT.dmg"
if command -v dmgbuild >/dev/null 2>&1; then
  # A two-resolution background, so it is sharp on Retina screens.
  BACKGROUND="$WORK/background.tiff"
  tiffutil -cat "$ROOT/assets/dmg/background.png" "$ROOT/assets/dmg/background@2x.png" \
    -out "$BACKGROUND" >/dev/null 2>&1
  dmgbuild -s "$ROOT/scripts/dmg-settings.py" \
    -D app="$APP" -D background="$BACKGROUND" -D icon="$APP/Contents/Resources/$NAME.icns" \
    "$NAME $VERSION" "$DMG" >/dev/null
else
  echo "dmgbuild not found: making a plain DMG (pip install dmgbuild for the installer window)" >&2
  STAGE="$WORK/dmg"
  mkdir -p "$STAGE"
  cp -R "$APP" "$STAGE/"
  ln -s /Applications "$STAGE/Applications"
  hdiutil create -quiet -volname "$NAME $VERSION" -srcfolder "$STAGE" -ov -format UDZO "$DMG"
fi

# ZIP of the bare app (ditto keeps the bundle structure and attributes).
ditto -c -k --norsrc --keepParent "$APP" "$DIST/$ARTIFACT.zip"

(cd "$DIST" && shasum -a 256 "$ARTIFACT.dmg" "$ARTIFACT.zip" > "$ARTIFACT.sha256")
ls -lh "$DIST"
