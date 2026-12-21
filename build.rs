#![forbid(unsafe_code)]

use std::env;
use std::path::{Path, PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=LUMEN_MPV_LIB_DIR");
    println!("cargo:rerun-if-env-changed=HOMEBREW_PREFIX");

    configure_mpv_link();
    embed_windows_resources();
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

/// Emits a Win32 `.res` file with the multi-resolution application icon (group ID 1,
/// loaded by `rune::set_app_icon_resource(1)`) and `VS_VERSION_INFO` for MSVC builds,
/// without requiring external crates or `rc.exe`.
fn embed_windows_resources() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows")
        || env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc")
    {
        return;
    }

    let icon_path = Path::new("assets/logo/lumen.ico");
    println!("cargo:rerun-if-changed={}", icon_path.display());

    let ico = std::fs::read(icon_path).expect("read assets/logo/lumen.ico");
    let version = env::var("CARGO_PKG_VERSION").expect("CARGO_PKG_VERSION");
    let fixed = parse_fixed_version(&version);
    let res = build_windows_res(&ico, &version, fixed);

    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR"));
    let res_path = out_dir.join("lumen.res");
    std::fs::write(&res_path, res).expect("write lumen.res");
    println!("cargo:rustc-link-arg-bin=lumen={}", res_path.display());
}

fn parse_fixed_version(version: &str) -> (u16, u16, u16, u16) {
    let (core, pre) = version.split_once('-').unwrap_or((version, ""));
    let mut parts = core.split('.').map(|p| p.parse::<u16>().unwrap_or(0));
    let major = parts.next().unwrap_or(0);
    let minor = parts.next().unwrap_or(0);
    let patch = parts.next().unwrap_or(0);
    let digits = pre
        .as_bytes()
        .iter()
        .rev()
        .take_while(|b| b.is_ascii_digit())
        .count();
    let build = pre[pre.len() - digits..].parse::<u16>().unwrap_or(0);
    (major, minor, patch, build)
}

fn align4(buf: &mut Vec<u8>) {
    while !buf.len().is_multiple_of(4) {
        buf.push(0);
    }
}

fn push_u16(buf: &mut Vec<u8>, v: u16) {
    buf.extend_from_slice(&v.to_le_bytes());
}

fn push_u32(buf: &mut Vec<u8>, v: u32) {
    buf.extend_from_slice(&v.to_le_bytes());
}

fn push_utf16_nul(buf: &mut Vec<u8>, s: &str) {
    for u in s.encode_utf16() {
        push_u16(buf, u);
    }
    push_u16(buf, 0);
}

fn push_res_entry(
    res: &mut Vec<u8>,
    res_type: u16,
    res_id: u16,
    memory_flags: u16,
    language_id: u16,
    data: &[u8],
) {
    push_u32(
        res,
        u32::try_from(data.len()).expect("resource payload fits in u32"),
    );
    push_u32(res, 32); // header size
    push_u16(res, 0xFFFF);
    push_u16(res, res_type);
    push_u16(res, 0xFFFF);
    push_u16(res, res_id);
    push_u32(res, 0); // DataVersion
    push_u16(res, memory_flags);
    push_u16(res, language_id);
    push_u32(res, 0); // Version
    push_u32(res, 0); // Characteristics
    res.extend_from_slice(data);
    align4(res);
}

fn build_windows_res(ico: &[u8], version: &str, fixed: (u16, u16, u16, u16)) -> Vec<u8> {
    assert!(ico.len() >= 6, "lumen.ico too short");
    let reserved = u16::from_le_bytes([ico[0], ico[1]]);
    let ico_type = u16::from_le_bytes([ico[2], ico[3]]);
    let count = u16::from_le_bytes([ico[4], ico[5]]);
    assert!(
        reserved == 0 && ico_type == 1 && count > 0,
        "invalid ICO header in assets/logo/lumen.ico"
    );
    let dir_end = 6 + usize::from(count) * 16;
    assert!(ico.len() >= dir_end, "truncated ICO directory");

    let mut res = Vec::with_capacity(ico.len() + 2048);
    // 32-byte empty .res file header.
    push_res_entry(&mut res, 0, 0, 0, 0, &[]);

    let mut group = Vec::with_capacity(6 + usize::from(count) * 14);
    push_u16(&mut group, 0);
    push_u16(&mut group, 1);
    push_u16(&mut group, count);

    for i in 0..usize::from(count) {
        let entry = &ico[6 + i * 16..6 + (i + 1) * 16];
        let size = u32::from_le_bytes([entry[8], entry[9], entry[10], entry[11]]) as usize;
        let offset = u32::from_le_bytes([entry[12], entry[13], entry[14], entry[15]]) as usize;
        let end = offset.checked_add(size).expect("ICO image offset overflow");
        assert!(end <= ico.len(), "truncated ICO image #{i}");
        let icon_id = u16::try_from(i + 1).expect("icon id fits in u16");
        // RT_ICON (3), MOVEABLE | DISCARDABLE (0x1010)
        push_res_entry(&mut res, 3, icon_id, 0x1010, 0x0409, &ico[offset..end]);
        group.extend_from_slice(&entry[0..12]);
        push_u16(&mut group, icon_id);
    }

    // RT_GROUP_ICON (14), ID 1, MOVEABLE | PURE | DISCARDABLE (0x1030)
    push_res_entry(&mut res, 14, 1, 0x1030, 0x0409, &group);

    let version_data = build_version_info(version, fixed);
    // RT_VERSION (16), ID 1, MOVEABLE | PURE (0x0030)
    push_res_entry(&mut res, 16, 1, 0x0030, 0x0409, &version_data);

    res
}

fn build_string_entry(key: &str, value: &str) -> Vec<u8> {
    let units: Vec<u16> = value.encode_utf16().chain([0]).collect();
    let mut out = Vec::new();
    push_u16(&mut out, 0); // wLength placeholder
    push_u16(
        &mut out,
        u16::try_from(units.len()).expect("value fits u16"),
    );
    push_u16(&mut out, 1); // wType = text
    push_utf16_nul(&mut out, key);
    align4(&mut out);
    for u in units {
        push_u16(&mut out, u);
    }
    let len = u16::try_from(out.len()).expect("string entry fits u16");
    out[0..2].copy_from_slice(&len.to_le_bytes());
    out
}

fn build_node(
    key: &str,
    w_type: u16,
    value_len: u16,
    value: &[u8],
    children: &[Vec<u8>],
) -> Vec<u8> {
    let mut out = Vec::new();
    push_u16(&mut out, 0); // wLength placeholder
    push_u16(&mut out, value_len);
    push_u16(&mut out, w_type);
    push_utf16_nul(&mut out, key);
    align4(&mut out);
    out.extend_from_slice(value);
    for (idx, child) in children.iter().enumerate() {
        if idx > 0 || !value.is_empty() {
            align4(&mut out);
        }
        out.extend_from_slice(child);
    }
    let len = u16::try_from(out.len()).expect("version node fits u16");
    out[0..2].copy_from_slice(&len.to_le_bytes());
    out
}

fn build_version_info(version: &str, fixed: (u16, u16, u16, u16)) -> Vec<u8> {
    let strings = [
        build_string_entry(
            "FileDescription",
            "Browse and play films and series from your media server",
        ),
        build_string_entry("FileVersion", version),
        build_string_entry("InternalName", "lumen"),
        build_string_entry("OriginalFilename", "lumen.exe"),
        build_string_entry("ProductName", "Lumen"),
        build_string_entry("ProductVersion", version),
    ];
    let string_table = build_node("040904b0", 1, 0, &[], &strings);
    let string_file_info = build_node("StringFileInfo", 1, 0, &[], &[string_table]);

    let translation_val = [0x09u8, 0x04, 0xB0, 0x04];
    let translation = build_node("Translation", 0, 4, &translation_val, &[]);
    let var_file_info = build_node("VarFileInfo", 1, 0, &[], &[translation]);

    let ver_ms = (u32::from(fixed.0) << 16) | u32::from(fixed.1);
    let ver_ls = (u32::from(fixed.2) << 16) | u32::from(fixed.3);
    let mut ffi = Vec::with_capacity(52);
    for word in [
        0xFEEF_04BDu32, // dwSignature
        0x0001_0000,    // dwStrucVersion
        ver_ms,         // dwFileVersionMS
        ver_ls,         // dwFileVersionLS
        ver_ms,         // dwProductVersionMS
        ver_ls,         // dwProductVersionLS
        0x0000_003F,    // dwFileFlagsMask
        0,              // dwFileFlags
        0x0004_0004,    // dwFileOS (VOS_NT_WINDOWS32)
        1,              // dwFileType (VFT_APP)
        0,              // dwFileSubtype
        0,              // dwFileDateMS
        0,              // dwFileDateLS
    ] {
        push_u32(&mut ffi, word);
    }

    build_node(
        "VS_VERSION_INFO",
        0,
        ffi.len() as u16,
        &ffi,
        &[string_file_info, var_file_info],
    )
}
