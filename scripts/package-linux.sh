#!/usr/bin/env bash
# Package a Linux x86_64 release tarball containing the binary, desktop entry, and icons.
set -euo pipefail

if [ $# -ne 3 ]; then
    echo "usage: scripts/package-linux.sh <version> <binary-path> <out-dir>" >&2
    exit 2
fi

version=$1
binary=$2
out_dir=$3

root=$(cd "$(dirname "$0")/.." && pwd)
app_id="dev.zekurio.Lumen"
stem="lumen-v${version}-x86_64-linux"
mkdir -p "$out_dir"

stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT

pkg="$stage/$stem"
install -Dm755 "$binary" "$pkg/bin/lumen"
if command -v strip >/dev/null 2>&1; then
    strip --strip-unneeded "$pkg/bin/lumen" 2>/dev/null || true
fi

install -Dm644 "$root/packaging/linux/${app_id}.desktop" \
    "$pkg/share/applications/${app_id}.desktop"
install -Dm644 "$root/packaging/linux/${app_id}.metainfo.xml" \
    "$pkg/share/metainfo/${app_id}.metainfo.xml"

for size in 512 256 128 64 48 32 24 16; do
    install -Dm644 "$root/assets/logo/lumen-icon-${size}.png" \
        "$pkg/share/icons/hicolor/${size}x${size}/apps/${app_id}.png"
done
install -Dm644 "$root/assets/logo/lumen-icon.svg" \
    "$pkg/share/icons/hicolor/scalable/apps/${app_id}.svg"
install -Dm644 "$root/LICENSE" "$pkg/LICENSE"

cat > "$pkg/INSTALL.txt" <<EOF
Lumen v${version} (Linux x86_64)

Requirements:
- libmpv (libmpv.so.2), libudev, xdg-utils, fontconfig, D-Bus, and Vulkan/Wayland or X11 libraries.

User-local install:
  cp -r bin share ~/.local/

System-wide install:
  sudo cp -r bin share /usr/local/

Nix users can run or install Lumen directly with bundled runtime libraries:
  nix run github:zekurio/lumen/v${version}
EOF

archive="$(cd "$out_dir" && pwd)/${stem}.tar.gz"
tar --sort=name --owner=0 --group=0 --numeric-owner -C "$stage" -czf "$archive" "$stem"
echo "Wrote $archive"
