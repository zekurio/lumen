#!/usr/bin/env bash
# Renders the start screen and every scene headless on Mesa's software Vulkan, each at the
# default window size and at the smallest one the user can resize to.
# Pass a directory to keep the PNGs. Without one they go to a temp directory.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --locked -j 1 --features devtools
export VK_DRIVER_FILES="${VK_DRIVER_FILES:-$LAVAPIPE_ICD}"
if [ $# -gt 0 ]; then
    out=$1
    mkdir -p "$out"
else
    out=$(mktemp -d)
    trap 'rm -rf "$out"' EXIT
fi
lumen=target/debug/lumen
small=640x360

# Verify the binary was built with Rune's headless CLI before snapping.
scenes=$("$lumen" --list-scenes)
test -n "$scenes"

# Writes one PNG and fails when the renderer left none.
snap() {
    local png=$1
    shift
    "$lumen" "$@" --snap "$png" 2> >(grep -v '^rune: ' >&2)
    test -s "$png"
}

snap "$out/window.png" --tree "$out/window.json"
snap "$out/window-small.png" --size "$small"
for scene in $scenes; do
    snap "$out/$scene.png" --scene "$scene"
    snap "$out/$scene-small.png" --scene "$scene" --size "$small"
done
echo "rendered $(echo "$scenes" | wc -w) scenes at two sizes"
