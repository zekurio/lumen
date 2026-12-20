#!/usr/bin/env bash
# Build a self-contained x86_64 AppImage bundling libmpv and its non-system codec libraries.
set -euo pipefail

if [ $# -ne 3 ]; then
    echo "usage: scripts/package-appimage.sh <version> <binary-path> <out-dir>" >&2
    exit 2
fi

version=$1
binary=$2
out_dir=$3

LINUXDEPLOY_URL="${LUMEN_LINUXDEPLOY_URL:-https://github.com/linuxdeploy/linuxdeploy/releases/download/1-alpha-20251107-1/linuxdeploy-x86_64.AppImage}"
LINUXDEPLOY_SHA256="${LUMEN_LINUXDEPLOY_SHA256:-c20cd71e3a4e3b80c3483cef793cda3f4e990aca14014d23c544ca3ce1270b4d}"
APPIMAGETOOL_URL="${LUMEN_APPIMAGETOOL_URL:-https://github.com/AppImage/appimagetool/releases/download/1.9.1/appimagetool-x86_64.AppImage}"
APPIMAGETOOL_SHA256="${LUMEN_APPIMAGETOOL_SHA256:-ed4ce84f0d9caff66f50bcca6ff6f35aae54ce8135408b3fa33abfc3cb384eb0}"

root=$(cd "$(dirname "$0")/.." && pwd)
app_id="dev.zekurio.Lumen"
mkdir -p "$out_dir"
out_abs=$(cd "$out_dir" && pwd)

stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT

tools_dir="${LUMEN_APPIMAGE_TOOLS_DIR:-$stage/tools}"
mkdir -p "$tools_dir"

fetch_tool() {
    local name=$1
    local url=$2
    local expected_sha=$3
    local dest="$tools_dir/$name"

    if [ ! -x "$dest" ]; then
        curl --fail --silent --show-error --location "$url" -o "$dest"
        if [ -n "$expected_sha" ]; then
            printf '%s  %s\n' "$expected_sha" "$dest" | sha256sum --check - >&2
        fi
        chmod +x "$dest"
    fi
    printf '%s\n' "$dest"
}

linuxdeploy=$(fetch_tool "linuxdeploy-x86_64.AppImage" "$LINUXDEPLOY_URL" "$LINUXDEPLOY_SHA256")
appimagetool=$(fetch_tool "appimagetool-x86_64.AppImage" "$APPIMAGETOOL_URL" "$APPIMAGETOOL_SHA256")

appdir="$stage/AppDir"
install -Dm755 "$binary" "$appdir/usr/bin/lumen"
if command -v strip >/dev/null 2>&1; then
    strip --strip-unneeded "$appdir/usr/bin/lumen" 2>/dev/null || true
fi

install -Dm644 "$root/packaging/linux/${app_id}.desktop" \
    "$appdir/usr/share/applications/${app_id}.desktop"
install -Dm644 "$root/packaging/linux/${app_id}.metainfo.xml" \
    "$appdir/usr/share/metainfo/${app_id}.metainfo.xml"
install -Dm644 "$root/LICENSE" \
    "$appdir/usr/share/licenses/lumen/LICENSE"

for size in 512 256 128 64 48 32 24 16; do
    install -Dm644 "$root/assets/logo/lumen-icon-${size}.png" \
        "$appdir/usr/share/icons/hicolor/${size}x${size}/apps/${app_id}.png"
done
install -Dm644 "$root/assets/logo/lumen-icon.svg" \
    "$appdir/usr/share/icons/hicolor/scalable/apps/${app_id}.svg"

# Bundle libmpv and non-system codec dependencies while keeping host GPU, display,
# D-Bus, fontconfig, and libc libraries per the AppImage excludelist.
NO_STRIP=1 "$linuxdeploy" --appimage-extract-and-run \
    --appdir "$appdir" \
    --executable "$appdir/usr/bin/lumen" \
    --desktop-file "$appdir/usr/share/applications/${app_id}.desktop" \
    --icon-file "$root/assets/logo/lumen-icon-256.png" \
    --icon-filename "$app_id"

out_file="$out_abs/lumen-v${version}-x86_64.AppImage"
ARCH=x86_64 VERSION="$version" "$appimagetool" --appimage-extract-and-run --no-appstream \
    "$appdir" "$out_file"
chmod +x "$out_file"

# Sanity-check that the produced AppImage extracts cleanly and bundles libmpv.so.2.
verify_dir="$stage/verify"
mkdir -p "$verify_dir"
(
    cd "$verify_dir"
    "$out_file" --appimage-extract >/dev/null
    test -x squashfs-root/usr/bin/lumen
    find squashfs-root/usr/lib -maxdepth 2 -name 'libmpv.so.2*' | grep -q .
)

echo "Wrote $out_file"
