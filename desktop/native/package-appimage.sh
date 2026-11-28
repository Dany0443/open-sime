#!/usr/bin/env bash
# Package an already-built Linux binary so the build host sets the glibc baseline.
set -euo pipefail

if [[ $# != 2 ]]; then
    printf 'Usage: %s <Linux executable> <output.AppImage>\n' "${0##*/}" >&2
    exit 2
fi

source_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
binary=$(realpath -- "$1")
output=$(realpath -- "$(dirname -- "$2")")/$(basename -- "$2")
app_id=md.sime.opensime.native
app_name='Open SIME Native'
icon="$source_dir/../src-tauri/icons/icon.png"
tool=${APPIMAGETOOL:-appimagetool}

if [[ "$output" != *.AppImage || -e "$output" || -L "$output" ]]; then
    printf 'Expected an unused .AppImage output path: %s\n' "$output" >&2
    exit 2
fi
version=$("$binary" --version)
version=${version#"$app_name "}
if ! [[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+([-+][0-9A-Za-z.+-]+)?$ ]]; then
    printf 'Could not read the native binary version.\n' >&2
    exit 2
fi

case "$(LC_ALL=C readelf -h -- "$binary" | sed -n 's/^[[:space:]]*Machine:[[:space:]]*//p')" in
    'Advanced Micro Devices X86-64') arch=x86_64 ;;
    AArch64) arch=aarch64 ;;
    *) printf 'Unsupported AppImage architecture.\n' >&2; exit 2 ;;
esac

work=$(mktemp -d -- "$(dirname -- "$output")/.open-sime-appimage.XXXXXX")
trap 'rm -rf -- "$work"' EXIT
appdir="$work/Open-SIME-Native.AppDir"
mkdir -p "$appdir/usr/bin" "$appdir/usr/share/applications" \
    "$appdir/usr/share/icons/hicolor/512x512/apps" "$appdir/usr/share/licenses/open-sime-native"
install -m 0755 "$binary" "$appdir/usr/bin/open-sime-native"
install -m 0644 "$source_dir/../../LICENSE" "$appdir/usr/share/licenses/open-sime-native/LICENSE"
install -m 0644 "$source_dir/fonts/LICENSE-Roboto" "$appdir/usr/share/licenses/open-sime-native/LICENSE-Roboto"
install -m 0644 "$icon" "$appdir/usr/share/icons/hicolor/512x512/apps/$app_id.png"
ln -s usr/bin/open-sime-native "$appdir/AppRun"
ln -s "usr/share/icons/hicolor/512x512/apps/$app_id.png" "$appdir/$app_id.png"
ln -s "$app_id.png" "$appdir/.DirIcon"

cat >"$appdir/usr/share/applications/$app_id.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=$app_name
Comment=School agenda client
Exec=open-sime-native
Icon=$app_id
StartupWMClass=$app_id
Terminal=false
Categories=Education;
DESKTOP
ln -s "usr/share/applications/$app_id.desktop" "$appdir/$app_id.desktop"

options=()
if [[ -n ${APPIMAGE_RUNTIME:-} ]]; then
    options+=(--runtime-file "$APPIMAGE_RUNTIME")
fi
ARCH=$arch VERSION=$version "$tool" "${options[@]}" "$appdir" "$work/result.AppImage"
# link(2) fails if another file appeared at the requested output path.
ln -T -- "$work/result.AppImage" "$output"
printf '%s\n' "$output"
