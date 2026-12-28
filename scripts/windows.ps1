# Builds dist/Pawskip.exe on Windows.
#
# Set PAWSKIP_THUMBPRINT to the thumbprint of a code signing certificate in the
# store of this user to sign the program. docs/Release.md has the details.
$ErrorActionPreference = "Stop"
Set-Location "$PSScriptRoot/.."
# Keep the home folder of whoever builds this out of the binary, and the
# Microsoft runtime in it, so that nothing has to be installed.
cargo build --locked --release --config "target.'cfg(all())'.rustflags=['--remap-path-prefix=$HOME=~', '-Ctarget-feature=+crt-static']"
if ($LASTEXITCODE -ne 0) { throw "Cargo build failed" }
$text = [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes("$PWD/target/release/pawskip.exe"))
if ($text -cmatch "VCRUNTIME140\.dll") { throw "Pawskip.exe needs the Microsoft runtime" }
New-Item -ItemType Directory -Path dist -Force | Out-Null
Copy-Item target/release/pawskip.exe dist/Pawskip.exe
if ($env:PAWSKIP_THUMBPRINT) {
    signtool sign /sha1 $env:PAWSKIP_THUMBPRINT /fd SHA256 /tr http://timestamp.digicert.com /td SHA256 dist/Pawskip.exe
    if ($LASTEXITCODE -ne 0) { throw "Signing failed" }
}
Copy-Item assets/OFL.txt, assets/Notices.txt, "native/Uninstall Pawskip.cmd" dist/
Copy-Item LICENSE dist/License.txt
$files = "Pawskip.exe", "Uninstall Pawskip.cmd", "License.txt", "Notices.txt", "OFL.txt" | ForEach-Object { "dist/$_" }
Compress-Archive -Path $files -DestinationPath dist/Pawskip-Windows-x64.zip -Force
