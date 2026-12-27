#!/bin/sh
# Cross build of dist/Pawskip.exe. Needs zig and cargo-zigbuild.
#
# Set PAWSKIP_SIGN to a command that signs the file it is given, for example a
# script around osslsigncode or azuresigntool. docs/Release.md has the details.
set -eu
cd "$(dirname "$0")/.."
# Keep the home folder of whoever builds this out of the binary.
cargo zigbuild --release --locked --target x86_64-pc-windows-gnu --config "target.'cfg(all())'.rustflags=['--remap-path-prefix=$HOME=~']"
mkdir -p dist
cp target/x86_64-pc-windows-gnu/release/pawskip.exe dist/Pawskip.exe
if [ -n "${PAWSKIP_SIGN:-}" ]; then "$PAWSKIP_SIGN" dist/Pawskip.exe; fi
cp assets/OFL.txt assets/Notices.txt "native/Uninstall Pawskip.cmd" dist/
cp LICENSE dist/License.txt
(cd dist && rm -f Pawskip-Windows-x64.zip && zip -q -X Pawskip-Windows-x64.zip Pawskip.exe "Uninstall Pawskip.cmd" License.txt Notices.txt OFL.txt)
echo "Built dist/Pawskip-Windows-x64.zip"
