"""Check the distributed ZIP, including PE resources and runtime dependencies."""

from pathlib import Path
import struct
import sys
import tomllib
import zipfile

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

    group = resource(app, 14, 1)  # RT_GROUP_ICON used by Rune
    require(struct.unpack_from("<HHH", group) == (0, 1, 7), "Invalid icon group")
    sizes = set()
    for w, h, _, _, _, _, size, index in struct.iter_unpack("<BBBBHHIH", group[6:]):
        icon = resource(app, 3, index)
        require(w == h and len(icon) == size > 0, f"Invalid icon {index}")
        sizes.add(w or 256)
    require(sizes == {16, 24, 32, 48, 64, 128, 256}, f"Unexpected icons: {sizes}")


def main(dist):
    version = tomllib.loads(Path("Cargo.toml").read_text())["package"]["version"]
    stem = f"lumen-v{version}-x86_64-windows"
    binaries = ["lumen.exe", "libmpv-2.dll", "vulkan-1.dll"]
    files = binaries + ["LICENSE", "VulkanRT-License.txt", "README.txt"]
    with zipfile.ZipFile(dist / f"{stem}.zip") as archive:
        require(sorted(archive.namelist()) == sorted(f"{stem}/{f}" for f in files),
                f"Unexpected archive contents: {archive.namelist()}")
        for name in files:
            payload = archive.read(f"{stem}/{name}")
            require(payload, f"Empty {name}")
            if name in binaries:
                with pefile.PE(data=payload, fast_load=True) as pe:
                    require(pe.FILE_HEADER.Machine == 0x8664, f"Expected x64 {name}")
                    if name == "lumen.exe":
                        pe.parse_data_directories(directories=[
                            pefile.DIRECTORY_ENTRY["IMAGE_DIRECTORY_ENTRY_RESOURCE"]])
                        check_app(pe, version)
    with pefile.PE(str(dist / f"{stem}-setup.exe"), fast_load=True) as setup:
        require(setup.is_exe(), "Invalid installer")
    print(f"Verified {stem} resources and packaging")


if __name__ == "__main__":
    main(Path(sys.argv[1]))
