#!/bin/sh
# Builds dist/Pawskip.app for Apple silicon and Intel.
#
# Without any settings the app is signed for this Mac only. For a release that
# opens without a warning, set these. docs/Release.md explains both.
#   PAWSKIP_IDENTITY  "Developer ID Application: Name (TEAMID)"
#   PAWSKIP_NOTARY    a profile saved with xcrun notarytool store-credentials
set -eu
cd "$(dirname "$0")/.."
export MACOSX_DEPLOYMENT_TARGET=12.0
app="dist/Pawskip.app"
zip="Pawskip-macOS.zip"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
for target in aarch64-apple-darwin x86_64-apple-darwin; do
    # Keep the home folder of whoever builds this out of the binary.
    cargo build --locked --release --target "$target" \
        --config "target.'cfg(all())'.rustflags=['--remap-path-prefix=$HOME=~']"
done
lipo -create -output "$app/Contents/MacOS/pawskip" \
    target/aarch64-apple-darwin/release/pawskip target/x86_64-apple-darwin/release/pawskip
chmod 755 "$app/Contents/MacOS/pawskip"
sed "s/@VERSION@/$version/" native/Info.plist > "$app/Contents/Info.plist"
cp assets/Pawskip.icns assets/OFL.txt assets/Notices.txt LICENSE "$app/Contents/Resources/"
plutil -lint "$app/Contents/Info.plist"
if [ -n "${PAWSKIP_IDENTITY:-}" ]; then
    codesign --force --options runtime --timestamp --sign "$PAWSKIP_IDENTITY" "$app"
else
    codesign --force --sign - --timestamp=none "$app"
fi
codesign --verify --strict "$app"
pack() { (cd dist && rm -f "$zip" && ditto -c -k --keepParent Pawskip.app "$zip"); }
pack
if [ -n "${PAWSKIP_NOTARY:-}" ]; then
    xcrun notarytool submit "dist/$zip" --keychain-profile "$PAWSKIP_NOTARY" --wait
    xcrun stapler staple "$app"
    pack
fi
echo "Built $app $version ($(lipo -archs "$app/Contents/MacOS/pawskip"))"
