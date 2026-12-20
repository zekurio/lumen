#!/usr/bin/env bash
# Assemble Lumen.app with relocated libmpv dylibs and package a .dmg and .zip.
set -euo pipefail

if [ $# -ne 4 ]; then
    echo "usage: scripts/package-macos.sh <version> <arch> <binary-path> <out-dir>" >&2
    exit 2
fi

version=$1
arch=$2
binary=$3
out_dir=$4

root=$(cd "$(dirname "$0")/.." && pwd)
app_id="dev.zekurio.Lumen"
short_version="${version%%-*}"
stem="lumen-v${version}-${arch}-macos"
mkdir -p "$out_dir"
out_abs=$(cd "$out_dir" && pwd)

stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT

app="$stage/Lumen.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Frameworks" "$app/Contents/Resources"

install -m755 "$binary" "$app/Contents/MacOS/lumen"
install -m644 "$root/LICENSE" "$app/Contents/Resources/LICENSE"

# Build Lumen.icns from the repository's PNG icons.
iconset="$stage/Lumen.iconset"
mkdir -p "$iconset"
cp "$root/assets/logo/lumen-icon-16.png" "$iconset/icon_16x16.png"
cp "$root/assets/logo/lumen-icon-32.png" "$iconset/icon_16x16@2x.png"
cp "$root/assets/logo/lumen-icon-32.png" "$iconset/icon_32x32.png"
cp "$root/assets/logo/lumen-icon-64.png" "$iconset/icon_32x32@2x.png"
cp "$root/assets/logo/lumen-icon-128.png" "$iconset/icon_128x128.png"
cp "$root/assets/logo/lumen-icon-256.png" "$iconset/icon_128x128@2x.png"
cp "$root/assets/logo/lumen-icon-256.png" "$iconset/icon_256x256.png"
cp "$root/assets/logo/lumen-icon-512.png" "$iconset/icon_256x256@2x.png"
cp "$root/assets/logo/lumen-icon-512.png" "$iconset/icon_512x512.png"
cp "$root/assets/logo/lumen-icon-1024.png" "$iconset/icon_512x512@2x.png"
iconutil -c icns "$iconset" -o "$app/Contents/Resources/Lumen.icns"

# Bundle a PEM CA certificate store so relocated libmpv can verify HTTPS streams on clean Macs
# without Homebrew installed.
brew_prefix="${HOMEBREW_PREFIX:-}"
if [ -z "$brew_prefix" ] && command -v brew >/dev/null 2>&1; then
    brew_prefix=$(brew --prefix 2>/dev/null || true)
fi
ca_src=""
for candidate in \
    "${brew_prefix:+$brew_prefix/etc/ca-certificates/cert.pem}" \
    "${brew_prefix:+$brew_prefix/opt/ca-certificates/share/ca-certificates/cacert.pem}" \
    "${brew_prefix:+$brew_prefix/etc/openssl@3/cert.pem}" \
    "/opt/homebrew/etc/ca-certificates/cert.pem" \
    "/opt/homebrew/etc/openssl@3/cert.pem" \
    "/usr/local/etc/ca-certificates/cert.pem" \
    "/usr/local/etc/openssl@3/cert.pem" \
    "/etc/ssl/cert.pem"; do
    if [ -n "$candidate" ] && [ -r "$candidate" ] && grep -q "BEGIN CERTIFICATE" "$candidate"; then
        ca_src="$candidate"
        break
    fi
done
if [ -z "$ca_src" ]; then
    echo "Could not locate a PEM CA bundle for libmpv TLS verification." >&2
    exit 1
fi
install -m644 "$ca_src" "$app/Contents/Resources/cacert.pem"

cat > "$app/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key>
  <string>en</string>
  <key>CFBundleDisplayName</key>
  <string>Lumen</string>
  <key>CFBundleExecutable</key>
  <string>lumen</string>
  <key>CFBundleIconFile</key>
  <string>Lumen</string>
  <key>CFBundleIdentifier</key>
  <string>${app_id}</string>
  <key>CFBundleInfoDictionaryVersion</key>
  <string>6.0</string>
  <key>CFBundleName</key>
  <string>Lumen</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>CFBundleShortVersionString</key>
  <string>${short_version}</string>
  <key>CFBundleVersion</key>
  <string>${version}</string>
  <key>LSApplicationCategoryType</key>
  <string>public.app-category.video</string>
  <key>LSMinimumSystemVersion</key>
  <string>13.0</string>
  <key>NSHighResolutionCapable</key>
  <true/>
</dict>
</plist>
EOF

# Bundle libmpv and transitive non-system Homebrew dylibs into Contents/Frameworks.
if ! command -v dylibbundler >/dev/null 2>&1; then
    echo "dylibbundler not found; install it with 'brew install dylibbundler'" >&2
    exit 1
fi

dylibbundler -od -b \
    -x "$app/Contents/MacOS/lumen" \
    -d "$app/Contents/Frameworks" \
    -p "@executable_path/../Frameworks/"

# macOS 15+ dyld aborts if any Mach-O carries duplicate LC_RPATH entries, which
# dylibbundler can leave behind when rewriting multiple upstream rpaths to the
# same bundle Frameworks path.
extract_rpaths() {
    otool -l "$1" | awk '
        $1 == "cmd" && $2 == "LC_RPATH" { in_rpath = 1; next }
        in_rpath && $1 == "path" {
            sub(/^ *path /, "")
            sub(/ \(offset [0-9]+\)$/, "")
            print
            in_rpath = 0
        }
    '
}

find "$app/Contents/MacOS" "$app/Contents/Frameworks" -type f | while IFS= read -r bin; do
    rpaths=$(extract_rpaths "$bin")
    [ -n "$rpaths" ] || continue
    dups=$(printf '%s\n' "$rpaths" | sort | uniq -d)
    [ -n "$dups" ] || continue
    while IFS= read -r rpath; do
        [ -n "$rpath" ] || continue
        while install_name_tool -delete_rpath "$rpath" "$bin" 2>/dev/null; do
            :
        done
        install_name_tool -add_rpath "$rpath" "$bin"
    done <<< "$dups"
done

# Verify no absolute Homebrew or /usr/local dylib paths leaked into the bundle.
leaked=$(
    find "$app/Contents/MacOS" "$app/Contents/Frameworks" -type f | while IFS= read -r bin; do
        otool -L "$bin" | tail -n +2 | awk '{print $1}' | grep -E '^(/opt/homebrew|/usr/local)/' || true
    done
)
if [ -n "$leaked" ]; then
    echo "Bundle still references non-relocated dynamic libraries:" >&2
    echo "$leaked" >&2
    exit 1
fi

dup_rpaths=$(
    find "$app/Contents/MacOS" "$app/Contents/Frameworks" -type f | while IFS= read -r bin; do
        dups=$(extract_rpaths "$bin" | sort | uniq -d)
        if [ -n "$dups" ]; then
            printf '%s: %s\n' "$bin" "$dups"
        fi
    done
)
if [ -n "$dup_rpaths" ]; then
    echo "Bundle still contains duplicate LC_RPATH entries:" >&2
    echo "$dup_rpaths" >&2
    exit 1
fi

# Sign inside-out: nested frameworks first, then the app bundle.
if [ -n "${APPLE_SIGNING_IDENTITY:-}" ]; then
    find "$app/Contents/Frameworks" -type f -name '*.dylib' -print0 | \
        xargs -0 -n 1 codesign --force --options runtime --timestamp --sign "$APPLE_SIGNING_IDENTITY"
    codesign --force --options runtime --timestamp --sign "$APPLE_SIGNING_IDENTITY" "$app"
else
    find "$app/Contents/Frameworks" -type f -name '*.dylib' -print0 | \
        xargs -0 -n 1 codesign --force --sign -
    codesign --force --sign - "$app"
fi
codesign --verify --deep --strict "$app"

zip_path="$out_abs/${stem}.zip"
rm -f "$zip_path"
ditto -c -k --sequesterRsrc --keepParent "$app" "$zip_path"

dmg_stage="$stage/dmg"
mkdir -p "$dmg_stage"
cp -R "$app" "$dmg_stage/Lumen.app"
ln -s /Applications "$dmg_stage/Applications"
dmg_path="$out_abs/${stem}.dmg"
rm -f "$dmg_path"
hdiutil create -volname "Lumen" -srcfolder "$dmg_stage" -ov -format UDZO "$dmg_path" >/dev/null

if [ -n "${APPLE_SIGNING_IDENTITY:-}" ] && \
   [ -n "${APPLE_NOTARY_KEY_BASE64:-}" ] && \
   [ -n "${APPLE_NOTARY_KEY_ID:-}" ] && \
   [ -n "${APPLE_NOTARY_ISSUER_ID:-}" ]; then
    notary_key="$stage/AuthKey.p8"
    umask 077
    printf '%s' "$APPLE_NOTARY_KEY_BASE64" | base64 --decode > "$notary_key"
    xcrun notarytool submit "$dmg_path" \
        --key "$notary_key" \
        --key-id "$APPLE_NOTARY_KEY_ID" \
        --issuer "$APPLE_NOTARY_ISSUER_ID" \
        --wait
    xcrun stapler staple "$dmg_path"
    xcrun notarytool submit "$zip_path" \
        --key "$notary_key" \
        --key-id "$APPLE_NOTARY_KEY_ID" \
        --issuer "$APPLE_NOTARY_ISSUER_ID" \
        --wait
fi

echo "Wrote $dmg_path and $zip_path"
