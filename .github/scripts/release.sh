#!/usr/bin/env bash
set -euo pipefail

fail() {
  printf '::error::%s\n' "$*" >&2
  exit 1
}

command=${1:-}
track=${2:-}
tag=${GITHUB_REF_NAME:-}
case "$track" in
  desktop) title='Open SIME Desktop'; source_dir=desktop ;;
  android) title='Open SIME Android & iOS'; source_dir=android/app ;;
  *) fail 'Expected the desktop or android release track.' ;;
esac

number='(0|[1-9][0-9]*)'
version_pattern="$number\.$number\.$number"
[[ ${GITHUB_REF:-} == "refs/tags/$tag" && $tag =~ ^$track-v$version_pattern$ ]] ||
  fail "Select an existing $track-vMAJOR.MINOR.PATCH tag."
version=${tag#"$track-v"}
commit=$(git rev-parse HEAD)
[[ $(git rev-parse "refs/tags/$tag^{commit}") == "$commit" ]] ||
  fail "The checked-out commit does not match $tag."
git merge-base --is-ancestor "$commit" refs/remotes/origin/main ||
  fail "$tag must point to a commit on main."

previous=$(git tag --merged "$commit" --list "$track-v*" --sort=-version:refname |
  awk -v current="$tag" -v pattern="^$track-v$version_pattern$" '
    $0 == current { found = 1; next }
    found && !previous && $0 ~ pattern { previous = $0 }
    END { print previous }
  ')

case "$track" in
  desktop)
    actual=$(sed -n 's/^version = "\([^"]*\)"$/\1/p' desktop/Cargo.toml)
    ;;
  android)
    manifest=android/app/build.gradle.kts
    actual=$(sed -nE 's/^[[:space:]]*versionName = "([^"]*)"$/\1/p' "$manifest")
    newest=$(git tag --merged refs/remotes/origin/main --list 'android-v*' --sort=-version:refname |
      awk -v pattern="^android-v$version_pattern$" '$0 ~ pattern && !newest { newest = $0 } END { print newest }')
    [[ $tag == "$newest" ]] || fail "$tag must be greater than $newest to release an Android update."
    ;;
esac
[[ $actual == "$version" ]] || fail "$tag expects version $version, but the project declares $actual."

if [[ $command == validate ]]; then
  printf 'Validated %s at %s\n' "$tag" "$commit"
  printf 'version=%s\n' "$version" >> "$GITHUB_OUTPUT"
  exit
fi
[[ $command == draft && -d ${3:-} ]] || fail 'Expected validate or draft with an artifact directory.'

# Check the live remote tag in case it changed after the build started.
remote_commit=$(gh api "repos/${GITHUB_REPOSITORY:?}/commits/$tag" --jq '.sha')
[[ $remote_commit == "$commit" ]] || fail "$tag no longer points to the built commit."

cd "$3"
case "$track" in
  desktop)
    artifacts=(
      Open-SIME-Desktop-linux-x64.AppImage
      Open-SIME-Desktop-linux-arm64.AppImage
      Open-SIME-Desktop-windows-x64-setup.exe
      Open-SIME-Desktop-windows-x64.zip
      Open-SIME-Desktop-windows-arm64-setup.exe
      Open-SIME-Desktop-windows-arm64.zip
      Open-SIME-Desktop-macos-universal.dmg
    )
    ;;
  android)
    ipa="Open-SIME-iOS-v$version-unsigned.ipa"
    artifacts=("Open-Sime-Android-v$version.apk" "Open-SIME-v$version.aab" "$ipa")
    ;;
esac
for file in "${artifacts[@]}"; do
  [[ -f $file && -s $file ]] || fail "Missing or empty $track asset: $file"
done
if [[ $track == android ]]; then
  python3 - "$ipa" "$version" <<'PY'
import plistlib, sys, zipfile

with zipfile.ZipFile(sys.argv[1]) as archive:
    app = "Payload/OpenSime.app/"
    info = plistlib.loads(archive.read(app + "Info.plist"))
    if info.get("CFBundleShortVersionString") != sys.argv[2]:
        sys.exit("IPA version does not match the mobile release tag")
    if info.get("CFBundleIdentifier") != "md.sime.opensime.preview" or not archive.getinfo(app + "OpenSime").file_size:
        sys.exit("Invalid Open SIME iPhone app")
    if archive.testzip() is not None:
        sys.exit("Corrupt IPA")
PY
fi
checksums="checksums-$track.txt"
sha256sum "${artifacts[@]}" > "$checksums"
artifacts+=("$checksums")
cd - >/dev/null
for index in "${!artifacts[@]}"; do
  artifacts[$index]="$3/${artifacts[$index]}"
done

source_marker="<!-- open-sime-source: $commit -->"
if existing=$(gh release view "$tag" --json isDraft,body 2>/dev/null); then
  jq -e '.isDraft == true' <<< "$existing" >/dev/null ||
    fail "$tag is already published. Use a new version."
  jq -e --arg marker "$source_marker" '.body | split("\n") | index($marker) != null' \
    <<< "$existing" >/dev/null ||
    fail "The draft for $tag cannot be verified against the built commit. Review it manually."
  gh release upload "$tag" --clobber "${artifacts[@]}"
else
  notes=$(mktemp)
  trap 'unlink "$notes"' EXIT
  {
    printf '%s %s\n\nBuilt from `%s`.\n\n%s\n' "$title" "$version" "$commit" "$source_marker"
    if [[ $track == desktop ]]; then
      printf '\nWindows is unsigned. macOS is ad-hoc signed and has no notarization ticket.\n'
    fi
    if [[ -n $previous ]]; then
      printf '\n### Changes since %s\n\n' "$previous"
      git log --format='- %s (%h)' "$previous..$commit" -- "$source_dir"
    fi
    if [[ $track == android ]]; then
      printf '\n### Downloads\n\nAndroid users can install the signed APK. The AAB is for Google Play.\n\nThe unsigned iPhone IPA requires signing before installation.\n'
      if [[ -n $previous ]]; then
        printf '\n### iOS\n\n'
        git log --format='- %s (%h)' "$previous..$commit" -- android/multiplatform
      fi
    fi
  } > "$notes"
  gh release create "$tag" "${artifacts[@]}" --verify-tag --target "$commit" \
    --title "$title $version" --notes-file "$notes" --draft --latest=false
fi

url=$(gh release view "$tag" --json url --jq '.url')
{
  printf '## %s %s draft ready\n\n' "$title" "$version"
  printf '[Review draft, packages and SHA-256 checksums](%s)\n\n' "$url"
  printf 'Source commit: `%s`\n\nReview and publish the draft manually when ready.\n' "$commit"
} >> "$GITHUB_STEP_SUMMARY"
