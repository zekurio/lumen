#!/usr/bin/env bash
# Called from the release job before app signing and after ZIP creation.
set -euo pipefail

mode=$1
app=$2
sdk=$3
plist="$app/Contents/Info.plist"
version=$(plutil -extract CFBundleVersion raw "$plist")
bundle=$(plutil -extract CFBundleIdentifier raw "$plist")
base="https://github.com/${GITHUB_REPOSITORY:?}/releases"
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-rc\.[0-9]+)?$ ]]

case "$mode" in
  embed)
    mkdir -p "$sdk"
    curl -fsSL --retry 3 https://github.com/sparkle-project/Sparkle/releases/download/2.11.0/Sparkle-2.11.0.tar.xz -o "$sdk/sdk.tar.xz"
    echo "34940e60a4f8a0b1c3bcbb8a6ecc15a0708b55d0b667e9a3bfc732df354bb89e  $sdk/sdk.tar.xz" | shasum -a 256 -c -
    tar xf "$sdk/sdk.tar.xz" -C "$sdk"
    framework="$app/Contents/Frameworks/Sparkle.framework"
    ditto "$sdk/Sparkle.framework" "$framework"
    cp "$sdk/LICENSE" "$app/Contents/Resources/Sparkle-LICENSE"

    # Derive the public key from a modern Sparkle 32-byte seed.
    public=$(printf '%s' "${SPARKLE_PRIVATE_KEY:?}" | /usr/bin/swift -e '
      import Foundation
      import CryptoKit
      let seed = Data(base64Encoded: FileHandle.standardInput.readDataToEndOfFile(), options: .ignoreUnknownCharacters)!
      let key = try Curve25519.Signing.PrivateKey(rawRepresentation: seed)
      print(key.publicKey.rawRepresentation.base64EncodedString())
    ')
    plutil -insert SUPublicEDKey -string "$public" "$plist"
    plutil -insert SUFeedURL -string "$base/latest/download/appcast.xml" "$plist"
    for flag in SUVerifyUpdateBeforeExtraction SURequireSignedFeed SURequireFeedBundleIdentifier; do
      plutil -insert "$flag" -bool YES "$plist"
    done

    if [[ -n "${APPLE_SIGNING_IDENTITY:-}" ]]; then
      # Preserve the XPC services' original entitlements.
      dir="$framework/Versions/B"
      for component in "$dir"/XPCServices/*.xpc "$dir/Autoupdate" "$dir/Updater.app" "$framework"; do
        /usr/bin/codesign --force --options runtime --timestamp --preserve-metadata=entitlements \
          --sign "$APPLE_SIGNING_IDENTITY" "$component"
      done
    fi
    /usr/bin/codesign --verify --deep --strict "$framework"
    ;;
  publish)
    zip=$4
    feed="$(dirname "$zip")/appcast.xml"
    [[ "$(basename "$zip")" == "lumen-v$version-aarch64-macos.zip" ]]
    minimum=$(plutil -extract LSMinimumSystemVersion raw "$plist")
    sign() {
      printf '%s' "${SPARKLE_PRIVATE_KEY:?}" | "$sdk/bin/sign_update" --ed-key-file - "$@"
    }
    attributes=$(sign "$zip")
    cat > "$feed" <<XML
<?xml version="1.0" encoding="utf-8"?>
<rss version="2.0" xmlns:sparkle="http://www.andymatuschak.org/xml-namespaces/sparkle">
  <channel>
    <title>Lumen</title>
    <sparkle:bundleIdentifier>$bundle</sparkle:bundleIdentifier>
    <item>
      <title>Lumen $version</title>
      <sparkle:version>$version</sparkle:version>
      <sparkle:minimumSystemVersion>$minimum</sparkle:minimumSystemVersion>
      <enclosure url="$base/download/v$version/$(basename "$zip")" type="application/octet-stream" $attributes />
    </item>
  </channel>
</rss>
XML
    sign "$feed"
    sign --verify "$feed"
    ;;
  *) exit 2 ;;
esac
