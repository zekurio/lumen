#!/usr/bin/env bash
# Renders the start screen and every scene headless on Mesa's software Vulkan, each at the
# default window size and at the smallest one the user can resize to.
# Pass a directory to keep the PNGs. Without one they go to a temp directory.
set -euo pipefail

if [ -n "${LUMEN_BIN:-}" ]; then
    lumen=$LUMEN_BIN
else
    cd "$(dirname "$0")/.."
    cargo_args=(build --locked --features devtools)
    if [ -n "${LUMEN_CARGO_JOBS:-}" ]; then
        cargo_args+=(-j "$LUMEN_CARGO_JOBS")
    fi
    cargo "${cargo_args[@]}"
    lumen=target/debug/lumen
fi

export VK_DRIVER_FILES="${VK_DRIVER_FILES:-$LAVAPIPE_ICD}"
if [ $# -gt 0 ]; then
    out=$1
    mkdir -p "$out"
else
    out=$(mktemp -d)
    trap 'rm -rf "$out"' EXIT
fi
small=640x360

# Verify the binary was built with Rune's headless CLI before snapping.
scenes=$("$lumen" --list-scenes)
test -n "$scenes"

jobs="${LUMEN_RENDER_JOBS:-$(nproc 2>/dev/null || getconf _NPROCESSORS_ONLN 2>/dev/null || echo 1)}"
if ! [ "$jobs" -ge 1 ] 2>/dev/null; then
    jobs=1
fi
if [ "$jobs" -gt 1 ] && [ -z "${LP_NUM_THREADS:-}" ]; then
    # Avoid N*nproc LLVMpipe thread oversubscription when snapping in parallel.
    export LP_NUM_THREADS=1
fi

# Writes one PNG and fails when the renderer left none.
snap() {
    local png=$1
    shift
    "$lumen" "$@" --snap "$png" 2> >(grep -v '^rune: ' >&2 || true)
    test -s "$png"
}

render_target() {
    local name=$1
    case "$name" in
        __window__)
            snap "$out/window.png" --tree "$out/window.json"
            ;;
        __window_small__)
            snap "$out/window-small.png" --size "$small"
            ;;
        *:small)
            local scene=${name%:small}
            snap "$out/$scene-small.png" --scene "$scene" --size "$small"
            ;;
        *-scrolled)
            # These scroll once they open, and the header fades to its solid ground.
            snap "$out/$name.png" --scene "$name" --at 1
            ;;
        *)
            snap "$out/$name.png" --scene "$name"
            ;;
    esac
}

export lumen small out
export -f snap render_target

{
    printf '%s\n' __window__ __window_small__
    for scene in $scenes; do
        printf '%s\n' "$scene" "${scene}:small"
    done
} | xargs -P "$jobs" -I {} bash -euo pipefail -c 'render_target "$1"' _ {}

echo "rendered $(echo "$scenes" | wc -w) scenes at two sizes (jobs=$jobs)"
