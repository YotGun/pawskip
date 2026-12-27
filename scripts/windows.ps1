$ErrorActionPreference = "Stop"
Set-Location "$PSScriptRoot/.."
# Keep the home folder of whoever builds this out of the binary.
cargo build --locked --release --config "target.'cfg(all())'.rustflags=['--remap-path-prefix=$HOME=~']"
if ($LASTEXITCODE -ne 0) { throw "Cargo build failed" }
New-Item -ItemType Directory -Path dist -Force | Out-Null
Copy-Item target/release/pawskip.exe dist/Pawskip.exe
Copy-Item assets/OFL.txt dist/
Compress-Archive -Path dist/Pawskip.exe,dist/OFL.txt -DestinationPath dist/Pawskip-Windows-x64.zip -Force
