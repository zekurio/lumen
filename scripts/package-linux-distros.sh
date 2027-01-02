#!/usr/bin/env bash
# Build native Linux distro packages (.deb, .rpm, Arch .pkg.tar.zst) via nfpm.
set -euo pipefail

if [ $# -ne 3 ]; then
    echo "usage: scripts/package-linux-distros.sh <version> <binary-path> <out-dir>" >&2
    exit 2
fi

version=$1
binary=$2
out_dir=$3

if ! command -v nfpm >/dev/null 2>&1; then
    echo "nfpm not found on PATH; install nfpm or run inside 'nix shell nixpkgs#nfpm'" >&2
    exit 1
fi

root=$(cd "$(dirname "$0")/.." && pwd)
mkdir -p "$out_dir"
out_abs=$(cd "$out_dir" && pwd)

stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT

staged_bin="$stage/lumen"
install -Dm755 "$binary" "$staged_bin"
if command -v strip >/dev/null 2>&1; then
    strip --strip-unneeded "$staged_bin" 2>/dev/null || true
fi

render_cfg() {
    local pkg_ver=$1
    local dst=$2
    LUMEN_VERSION="$pkg_ver" LUMEN_BINARY="$staged_bin" python3 - "$root/packaging/linux/nfpm.yaml" "$dst" <<'PY'
import os, pathlib, sys
src, dst = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2])
text = src.read_text(encoding="utf-8")
text = text.replace("${LUMEN_VERSION}", os.environ["LUMEN_VERSION"])
text = text.replace("${LUMEN_BINARY}", os.environ["LUMEN_BINARY"])
dst.write_text(text, encoding="utf-8")
PY
}

# Arch pacman sorts `0.2.0rc1` before `0.2.0`, whereas nfpm's semver archlinux
# packager drops `-rc.1` from `.PKGINFO` pkgver unless folded into the base string.
arch_version="$version"
if [[ "$version" == *-* ]]; then
    base="${version%%-*}"
    pre="${version#*-}"
    # Keep date and run separate so e.g. nightly20270103.10 sorts after .9.
    arch_version="${base}${pre/./}"
fi

for packager in deb rpm archlinux; do
    cfg="$stage/nfpm-${packager}.yaml"
    if [ "$packager" = "archlinux" ]; then
        render_cfg "$arch_version" "$cfg"
    else
        render_cfg "$version" "$cfg"
    fi
    (
        cd "$root"
        nfpm pkg \
            --config "$cfg" \
            --packager "$packager" \
            --target "$out_abs"
    )
done

ls -la "$out_abs"
