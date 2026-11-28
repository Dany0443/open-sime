#!/usr/bin/env bash
# On a Mac, build with: cargo build --manifest-path desktop/native/Cargo.toml --locked --release
# For a universal bundle, combine both macOS target binaries with xcrun lipo first.
set -euo pipefail

if [[ $# != 2 ]]; then
    printf 'Usage: %s <macOS executable> <output.app or output.dmg>\n' "${0##*/}" >&2
    exit 2
fi

source_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
binary=$(cd -- "$(dirname -- "$1")" && pwd)/$(basename -- "$1")
output=$(cd -- "$(dirname -- "$2")" && pwd)/$(basename -- "$2")
app_id=md.sime.opensime.native
app_name='Open SIME Native'
executable=open-sime-native
host=$(uname -s)

if [[ ! ( "$output" == *.app || "$output" == *.dmg ) || -e "$output" || -L "$output" ]]; then
    printf 'Expected an unused .app or .dmg output path: %s\n' "$output" >&2
    exit 2
fi
if [[ "$output" == *.dmg && "$host" != Darwin ]]; then
    printf 'Creating a DMG requires macOS and hdiutil.\n' >&2
    exit 2
fi

if [[ ! -f "$binary" || "$(LC_ALL=C file -Lb "$binary")" != Mach-O*executable* ]]; then
    printf 'Expected a Mach-O executable: %s\n' "$binary" >&2
    exit 2
fi

version=$(sed -n 's/^version = "\([0-9]*\.[0-9]*\.[0-9]*\)".*$/\1/p' "$source_dir/Cargo.toml")
if [[ ! "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
    printf 'Could not read the native package version.\n' >&2
    exit 2
fi

work=$(mktemp -d "$(dirname -- "$output")/.open-sime-macos.XXXXXX")
trap 'rm -rf -- "$work"' EXIT
if [[ "$output" == *.dmg ]]; then
    bundle="$work/volume/$app_name.app"
else
    bundle="$work/${output##*/}"
fi
contents="$bundle/Contents"
mkdir -p "$contents/MacOS" "$contents/Resources"
install -m 0755 "$binary" "$contents/MacOS/$executable"
install -m 0644 "$source_dir/../src-tauri/icons/icon.icns" "$contents/Resources/OpenSIME.icns"
install -m 0644 "$source_dir/../../LICENSE" "$contents/Resources/LICENSE"
install -m 0644 "$source_dir/fonts/LICENSE-Roboto" "$contents/Resources/LICENSE-Roboto"

cat >"$contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDisplayName</key>
    <string>$app_name</string>
    <key>CFBundleName</key>
    <string>$app_name</string>
    <key>CFBundleIdentifier</key>
    <string>$app_id</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleExecutable</key>
    <string>$executable</string>
    <key>CFBundleIconFile</key>
    <string>OpenSIME.icns</string>
    <key>CFBundleShortVersionString</key>
    <string>$version</string>
    <key>CFBundleVersion</key>
    <string>$version</string>
</dict>
</plist>
PLIST

# Ad-hoc signing is for local preview builds. Sign and verify before publishing the bundle.
if [[ "$host" == Darwin ]]; then
    plutil -lint "$contents/Info.plist"
    codesign --force --sign - "$bundle"
    codesign --verify --strict "$bundle"
fi

if [[ "$output" == *.dmg ]]; then
    ln -s /Applications "$work/volume/Applications"
    image="$work/native.dmg"
    hdiutil create -srcfolder "$work/volume" -volname "$app_name" -format UDZO -fs HFS+ "$image"
    hdiutil verify "$image"
    ln -n "$image" "$output"
else
    # Reserve the destination first so a concurrently created bundle is never overwritten.
    mkdir "$output"
    if ! mv "$contents" "$output/Contents"; then
        rmdir "$output"
        exit 1
    fi
fi
printf '%s\n' "$output"
