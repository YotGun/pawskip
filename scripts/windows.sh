#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
# Keep the home folder of whoever builds this out of the binary.
cargo zigbuild --release --locked --target x86_64-pc-windows-gnu --config "target.'cfg(all())'.rustflags=['--remap-path-prefix=$HOME=~']"
mkdir -p dist
cp target/x86_64-pc-windows-gnu/release/pawskip.exe dist/Pawskip.exe
cp assets/OFL.txt dist/
(cd dist && zip -q -X Pawskip-Windows-x64.zip Pawskip.exe OFL.txt)
echo "Built dist/Pawskip-Windows-x64.zip"
