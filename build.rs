use std::{env, fs, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=native/macos.m");
    println!("cargo:rerun-if-changed=native/pawskip.rc");
    println!("cargo:rerun-if-changed=native/pawskip.manifest");
    println!("cargo:rerun-if-changed=assets/Pawskip.ico");
    // The tests leave their pictures there.
    let _ = fs::create_dir_all("target");
    match env::var("CARGO_CFG_TARGET_OS").unwrap().as_str() {
        "macos" => {
            let mut native = cc::Build::new();
            native.file("native/macos.m").flag("-fobjc-arc");
            if env::var_os("CARGO_FEATURE_PUBLIC_API").is_some() {
                native.define("PAW_PUBLIC", None);
            }
            native.compile("pawskip_native");
            for fw in [
                "Carbon",
                "Cocoa",
                "CoreAudio",
                "CoreGraphics",
                "IOKit",
                "QuartzCore",
                "ServiceManagement",
            ] {
                println!("cargo:rustc-link-lib=framework={fw}");
            }
        }
        "windows" => {
            // The version lives in Cargo.toml and nowhere else.
            let folder = PathBuf::from(env::var_os("OUT_DIR").unwrap());
            let version = env::var("CARGO_PKG_VERSION").unwrap();
            let root = env::var("CARGO_MANIFEST_DIR").unwrap().replace('\\', "/");
            for file in ["pawskip.rc", "pawskip.manifest"] {
                let text = fs::read_to_string(format!("native/{file}"))
                    .unwrap()
                    .replace("@ROOT@", &root)
                    .replace("@COMMAS@", &version.replace('.', ","))
                    .replace("@VERSION@", &version);
                fs::write(folder.join(file), text).unwrap();
            }
            let out = folder.join("pawskip.res");
            let mut rc = if cfg!(windows) {
                cc::windows_registry::find(&env::var("TARGET").unwrap(), "rc.exe")
                    .unwrap_or_else(|| Command::new("rc.exe"))
            } else {
                let mut cmd = Command::new("zig");
                cmd.arg("rc");
                cmd
            };
            if rc
                .arg("/fo")
                .arg(&out)
                .arg("pawskip.rc")
                .current_dir(&folder)
                .status()
                .is_ok_and(|r| r.success())
            {
                println!("cargo:rustc-link-arg={}", out.display());
            } else {
                panic!(
                    "The resource compiler is missing. Install zig, or the Windows SDK on Windows."
                );
            }
        }
        "linux" => {}
        _ => panic!("Pawskip supports macOS, Windows and Linux"),
    }
}
