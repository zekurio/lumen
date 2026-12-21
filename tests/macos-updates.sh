#!/usr/bin/env bash
# Exercise the release scripts with a disposable key and an AppKit host.
set -euo pipefail
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
app="$stage/Lumen.app"
mkdir -p "$app/Contents/"{Frameworks,Resources,MacOS}
cat > "$app/Contents/Info.plist" <<'PLIST'
<plist version="1.0"><dict>
  <key>CFBundleVersion</key><string>1.2.3</string>
  <key>CFBundleIdentifier</key><string>dev.zekurio.TestLumen</string>
  <key>CFBundleExecutable</key><string>test</string>
  <key>LSMinimumSystemVersion</key><string>13.0</string>
  <key>SUEnableAutomaticChecks</key><false/>
</dict></plist>
PLIST

cat > "$stage/test.m" <<'OBJC'
#import <AppKit/AppKit.h>
int main(void) {
    @autoreleasepool {
        [NSApplication sharedApplication];
        NSMenu *menu = [NSMenu new];
        NSMenuItem *item = [NSMenuItem new];
        [menu addItem:item];
        item.submenu = [NSMenu new];
        NSApp.mainMenu = menu;
        [NSNotificationCenter.defaultCenter
            postNotificationName:NSApplicationDidFinishLaunchingNotification object:NSApp];
        return ![item.submenu.itemArray.firstObject.target respondsToSelector:@selector(checkForUpdates:)];
    }
}
OBJC
/usr/bin/clang -fobjc-arc -framework AppKit packaging/macos/Updater.m "$stage/test.m" \
  -o "$app/Contents/MacOS/test"
SPARKLE_PRIVATE_KEY=$(openssl rand -base64 32)
export SPARKLE_PRIVATE_KEY GITHUB_REPOSITORY=zekurio/lumen
bash scripts/macos-updates.sh embed "$app" "$stage/sdk"
/usr/bin/codesign --force --sign - "$app"
/usr/bin/codesign --verify --deep --strict "$app"
"$app/Contents/MacOS/test"

zip="$stage/lumen-v1.2.3-aarch64-macos.zip"
ditto -c -k --keepParent "$app" "$zip"
bash scripts/macos-updates.sh publish "$app" "$stage/sdk" "$zip"
signature=$(xmllint --xpath 'string(//enclosure/@*[local-name()="edSignature"])' "$stage/appcast.xml")
printf '%s' "$SPARKLE_PRIVATE_KEY" | "$stage/sdk/bin/sign_update" --ed-key-file - --verify "$zip" "$signature"
