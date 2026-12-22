#![forbid(unsafe_code)]
use std::{env, path::Path};
fn main() {
    println!("cargo:rerun-if-env-changed=LUMEN_MPV_LIB_DIR");
    println!("cargo:rerun-if-env-changed=HOMEBREW_PREFIX");

    configure_mpv_link();
}
fn configure_mpv_link() {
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
