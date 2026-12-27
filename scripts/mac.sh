#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
export MACOSX_DEPLOYMENT_TARGET=12.0
app="dist/Pawskip.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
# Keep the home folder of whoever builds this out of the binary.
cargo build --locked --release --config "target.'cfg(all())'.rustflags=['--remap-path-prefix=$HOME=~']"
install -m 755 target/release/pawskip "$app/Contents/MacOS/pawskip"
cp native/Info.plist "$app/Contents/"
cp assets/Pawskip.icns assets/OFL.txt "$app/Contents/Resources/"
plutil -lint "$app/Contents/Info.plist"
codesign --force --sign - --timestamp=none "$app"
codesign --verify --strict "$app"
(cd dist && rm -f Pawskip-macOS-arm64.zip && ditto -c -k --keepParent Pawskip.app Pawskip-macOS-arm64.zip)
echo "Built $app"
