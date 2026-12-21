use std::{env, path::Path};

fn main() {
    println!("cargo:rerun-if-env-changed=LUMEN_MPV_LIB_DIR");
    println!("cargo:rerun-if-env-changed=HOMEBREW_PREFIX");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rerun-if-changed=packaging/macos/Updater.m");
        let object = std::path::PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("Updater.o");
        let status = std::process::Command::new(env::var_os("CC").unwrap_or_else(|| "cc".into()))
            .args(["-fobjc-arc", "-c", "packaging/macos/Updater.m", "-o"])
            .arg(&object)
            .status()
            .expect("compile macOS updater");
        assert!(status.success(), "macOS updater compilation failed");
        println!("cargo:rustc-link-arg={}", object.display());
        println!("cargo:rustc-link-lib=framework=AppKit");
    }

    if let Ok(dir) = env::var("LUMEN_MPV_LIB_DIR") {
        let dir = dir.trim();
        if !dir.is_empty() {
            println!("cargo:rustc-link-search=native={dir}");
            return;
        }
    }

    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        let mut candidates = Vec::new();
        if let Ok(prefix) = env::var("HOMEBREW_PREFIX") {
            let prefix = prefix.trim();
            if !prefix.is_empty() {
                candidates.push(format!("{prefix}/lib"));
            }
        }
        candidates.push("/opt/homebrew/lib".to_string());
        candidates.push("/usr/local/lib".to_string());

        for dir in candidates {
            if Path::new(&dir).join("libmpv.dylib").exists() {
                println!("cargo:rustc-link-search=native={dir}");
                break;
            }
        }
    }
}
