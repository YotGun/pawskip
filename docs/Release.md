# Releasing Pawskip

The version lives in `Cargo.toml`. The Mac bundle, the Windows file details, `pawskip --version` and the App page of the panel all read it from there.

```sh
cargo test --release
./scripts/notices.py     # only after changing dependencies
./scripts/mac.sh         # dist/Pawskip-macOS.zip, Apple silicon and Intel
./scripts/windows.sh     # dist/Pawskip-Windows-x64.zip
./scripts/linux.sh       # dist/Pawskip-Linux-x64.tar.gz and dist/Pawskip-Linux-arm64.tar.gz
```

Write the notes in `.github/releases/v0.3.1.md`, then push a tag such as `v0.3.1`. [The release workflow](../.github/workflows/release.yml) tests all three systems, builds each archive on its own system and publishes them. **Check for updates** compares that tag with the running version, so the tag has to be a plain version number.

The workflow has no certificates, so its archives are unsigned.

## What works without a certificate

Everything in the app itself. The archives are complete and only the first start is less smooth:

- macOS blocks the first start until someone allows it under **System Settings, Privacy & Security, Open Anyway**.
- Windows SmartScreen shows a warning with **More info** and **Run anyway**. The file details show the name and the version, but the publisher is unknown.

- Linux has no such check. The archive keeps the program executable, so it starts right after extracting it.

## What needs a certificate

### Apple Developer ID

This needs a paid membership in the Apple Developer Program. No change to the code is necessary.

1. Create a **Developer ID Application** certificate and install it in the keychain of this Mac.
2. Save the notary login once: `xcrun notarytool store-credentials pawskip`.
3. Build with both names:

```sh
PAWSKIP_IDENTITY="Developer ID Application: Name (TEAMID)" PAWSKIP_NOTARY=pawskip ./scripts/mac.sh
```

The script signs with the hardened runtime, sends the archive to Apple, staples the answer and packs it again. Check the result with `spctl -a -vv dist/Pawskip.app`. This path has not run yet, because it needs the certificate.

### Windows Authenticode

This needs a code signing certificate or a signing service such as the one in Azure. New certificates come on a hardware token or in the cloud, so signing usually happens through a tool.

- On Windows, with the certificate in the store: set `PAWSKIP_THUMBPRINT` and run `scripts/windows.ps1`.
- From the Mac: set `PAWSKIP_SIGN` to a program that signs the file it is given, and run `scripts/windows.sh`.

A signature shows the publisher at once. SmartScreen may still warn until enough people have used the signed file.

## Mac App Store

The full app cannot go there. Replacing the arrow over other apps needs calls that Apple does not document, and the store does not accept those. The sandbox is a second hurdle that nobody has tested.

`cargo build --release --features public-api` leaves all of these calls out. The pet still works, but the toy floats next to the usual arrow and the arrow stays visible. That build is the place to start if the store ever matters.

Outside the store these calls are allowed. Each one is looked up while the app runs and has a replacement, so a macOS update that removes one makes the app plainer and does not stop it.
