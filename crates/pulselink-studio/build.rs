use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=app.rc");
    println!("cargo:rerun-if-changed=app.ico");
    println!("cargo:rerun-if-changed=../../ui/index.html");
    println!("cargo:rerun-if-changed=../../ui/i18n/th.json");
    println!("cargo:rerun-if-changed=../../ui/i18n/en.json");

    if env::var("CARGO_CFG_TARGET_OS").unwrap_or_default() != "windows" {
        return;
    }

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();

    if target_env == "gnu" {
        let res_obj = out_dir.join("app_icon.o");
        let windres = ["x86_64-w64-mingw32-windres", "windres", "llvm-windres"]
            .into_iter()
            .find(|tool| Command::new(tool).arg("--version").output().is_ok());
        if let Some(tool) = windres {
            if let Ok(s) = Command::new(tool)
                .args(["app.rc", "-O", "coff", "-o"])
                .arg(&res_obj)
                .status()
            {
                if s.success() {
                    println!("cargo:rustc-link-arg={}", res_obj.display());
                }
            }
        }
    } else if target_env == "msvc" {
        let res_file = out_dir.join("app_icon.res");
        if let Ok(s) = Command::new("rc.exe")
            .args(["/nologo", "/fo"])
            .arg(&res_file)
            .arg("app.rc")
            .status()
        {
            if s.success() {
                println!("cargo:rustc-link-arg={}", res_file.display());
            }
        }
    }
}
