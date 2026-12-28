#!/bin/sh
# Builds dist/Pawskip-Linux-x64.tar.gz and dist/Pawskip-Linux-arm64.tar.gz.
#
# The program is one file that needs no library of the system, so it runs on
# every distribution. On Linux this builds the archive for this processor and
# needs musl-gcc. From a Mac it builds both and needs zig and cargo-zigbuild.
set -eu
cd "$(dirname "$0")/.."
if [ "$(uname)" = Linux ]; then build=build all=$(uname -m); else build=zigbuild all="x86_64 aarch64"; fi
for cpu in $all; do
    # Keep the home folder of whoever builds this out of the binary.
    cargo "$build" --locked --release --target "$cpu-unknown-linux-musl" \
        --config "target.'cfg(all())'.rustflags=['--remap-path-prefix=$HOME=~']"
    if [ "$cpu" = x86_64 ]; then name=Pawskip-Linux-x64; else name=Pawskip-Linux-arm64; fi
    folder="dist/linux-$cpu/Pawskip"
    mkdir -p "$folder"
    cp "target/$cpu-unknown-linux-musl/release/pawskip" assets/OFL.txt assets/Notices.txt "native/Start.txt" "$folder/"
    cp LICENSE "$folder/License.txt"
    chmod 755 "$folder/pawskip"
    # The two versions of tar name these differently. Neither may add who built it.
    if tar --version | grep -q GNU; then
        set -- --owner=0 --group=0 --numeric-owner
    else
        set -- --uid 0 --gid 0 --uname "" --gname ""
    fi
    COPYFILE_DISABLE=1 tar "$@" -czf "dist/$name.tar.gz" -C "dist/linux-$cpu" Pawskip
    echo "Built dist/$name.tar.gz"
done
