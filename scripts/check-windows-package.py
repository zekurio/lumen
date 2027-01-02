"""Check the Windows NSIS installer, including bundled PE resources and payload files."""

from pathlib import Path
import shutil
import struct
import subprocess
import sys
import tempfile
import tomllib

import pefile


def require(condition, message):
    if not condition:
        raise SystemExit(message)


def resource(pe, kind, index):
    types = pe.DIRECTORY_ENTRY_RESOURCE.entries
    entries = next(t for t in types if t.id == kind).directory.entries
    entry = next(r for r in entries if r.id == index)
    data = entry.directory.entries[0].data.struct
    return pe.get_data(data.OffsetToData, data.Size)


def check_app(app, version):
    strings = app.FileInfo[0][0].StringTable[0].entries
    for key, value in {
        b"ProductName": b"Lumen",
        b"OriginalFilename": b"lumen.exe",
        b"FileVersion": version.encode(),
        b"ProductVersion": version.encode(),
    }.items():
        require(strings.get(key) == value, f"Incorrect {key!r} in lumen.exe")

    core, _, pre = version.partition("-")
    major, minor, patch = map(int, core.split("."))
    build = min(int(pre.rsplit(".", 1)[-1]), 65535) if pre else 0
    fixed = app.VS_FIXEDFILEINFO[0]
    for field in ("FileVersion", "ProductVersion"):
        require(getattr(fixed, field + "MS") == (major << 16 | minor), f"Incorrect {field}MS")
        require(getattr(fixed, field + "LS") == (patch << 16 | build), f"Incorrect {field}LS")
    require(bool(fixed.FileFlags & 2) == bool(pre), "Incorrect prerelease flag")

    group = resource(app, 14, 1)  # RT_GROUP_ICON used by Rune
    require(struct.unpack_from("<HHH", group) == (0, 1, 7), "Invalid icon group")
    sizes = set()
    for w, h, _, _, _, _, size, index in struct.iter_unpack("<BBBBHHIH", group[6:]):
        icon = resource(app, 3, index)
        require(w == h and len(icon) == size > 0, f"Invalid icon {index}")
        sizes.add(w or 256)
    require(sizes == {16, 24, 32, 48, 64, 128, 256}, f"Unexpected icons: {sizes}")


def find_7z():
    found = shutil.which("7z")
    if found:
        return found
    candidate = Path(r"C:\Program Files\7-Zip\7z.exe")
    if candidate.is_file():
        return str(candidate)
    raise SystemExit("7z executable not found on PATH or in C:\\Program Files\\7-Zip")


def main(dist):
    version = tomllib.loads(Path("Cargo.toml").read_text())["package"]["version"]
    stem = f"lumen-v{version}-x86_64-windows"
    setup_path = dist / f"{stem}-setup.exe"
    require(setup_path.is_file(), f"Missing installer {setup_path}")
    require(not (dist / f"{stem}.zip").exists(), f"Unexpected portable archive {stem}.zip")

    with pefile.PE(str(setup_path), fast_load=True) as setup:
        require(setup.is_exe(), "Invalid installer")

    binaries = ["lumen.exe", "libmpv-2.dll", "vulkan-1.dll"]
    files = binaries + ["LICENSE", "VulkanRT-License.txt", "README.txt"]
    with tempfile.TemporaryDirectory(prefix="lumen-nsis-check-") as tmp:
        out_dir = Path(tmp)
        proc = subprocess.run(
            [find_7z(), "x", "-y", f"-o{out_dir}", str(setup_path)],
            capture_output=True,
            text=True,
            check=False,
        )
        require(proc.returncode == 0, f"7z failed to extract installer:\n{proc.stderr}")

        for name in files:
            extracted = out_dir / name
            require(extracted.is_file(), f"Missing {name} inside installer")
            payload = extracted.read_bytes()
            require(payload, f"Empty {name}")
            if name in binaries:
                with pefile.PE(data=payload, fast_load=True) as pe:
                    require(pe.FILE_HEADER.Machine == 0x8664, f"Expected x64 {name}")
                    if name == "lumen.exe":
                        pe.parse_data_directories(
                            directories=[
                                pefile.DIRECTORY_ENTRY["IMAGE_DIRECTORY_ENTRY_RESOURCE"]
                            ]
                        )
                        check_app(pe, version)

    print(f"Verified {stem}-setup.exe resources and payload")


if __name__ == "__main__":
    main(Path(sys.argv[1]))
