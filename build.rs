use std::{env, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=native/macos.m");
    println!("cargo:rerun-if-changed=native/pawskip.rc");
    println!("cargo:rerun-if-changed=assets/Pawskip.ico");
    match env::var("CARGO_CFG_TARGET_OS").unwrap().as_str() {
        "macos" => {
            cc::Build::new()
                .file("native/macos.m")
                .flag("-fobjc-arc")
                .compile("pawskip_native");
            for fw in [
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
            let out = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("pawskip.res");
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
                .arg("native/pawskip.rc")
                .status()
                .is_ok_and(|r| r.success())
            {
                println!("cargo:rustc-link-arg={}", out.display());
            } else {
                println!("cargo:warning=Resource compiler unavailable, using default icon");
            }
        }
        _ => panic!("Pawskip supports macOS and Windows"),
    }
}
