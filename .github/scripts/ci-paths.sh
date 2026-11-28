#!/usr/bin/env bash
set -euo pipefail

web=false
desktop_tools=false
legacy_desktop=false
native_desktop=false
android=false

# A manual run or a push without a usable before-commit checks everything.
if [[ ${1:-} == --all || -z ${1:-} ]] || ! git cat-file -e "$1^{commit}" 2>/dev/null; then
  web=true
  desktop_tools=true
  legacy_desktop=true
  native_desktop=true
  android=true
else
  paths=$(mktemp)
  trap 'unlink "$paths"' EXIT
  git diff --no-renames --name-only -z "$1" HEAD -- > "$paths"
  while IFS= read -r -d '' file; do
    case "$file" in
      web/*) web=true; desktop_tools=true ;;
      desktop/native/*) native_desktop=true ;;
      desktop/src-tauri/icons/icon.png|desktop/src-tauri/icons/icon.icns)
        native_desktop=true; legacy_desktop=true; desktop_tools=true ;;
      desktop/src-tauri/*|desktop/scripts/*|desktop/dist-tauri/*|desktop/package*.json)
        legacy_desktop=true; desktop_tools=true ;;
      desktop/tests/*) desktop_tools=true ;;
      android/app/src/test/resources/fixtures/portal/*) android=true; native_desktop=true ;;
      android/*) android=true ;;
      .github/workflows/android-ci.yml|.github/workflows/android-release.yml)
        android=true; desktop_tools=true ;;
      .github/workflows/desktop-native.yml|.github/workflows/release.yml)
        native_desktop=true; desktop_tools=true ;;
      .github/scripts/release.sh) native_desktop=true; android=true; desktop_tools=true ;;
      LICENSE) native_desktop=true ;;
      .github/workflows/ci.yml|.github/scripts/ci-paths.sh)
        web=true; desktop_tools=true; legacy_desktop=true; native_desktop=true; android=true ;;
      .github/*) desktop_tools=true ;;
    esac
  done < "$paths"
fi

printf '%s\n' "web=$web" "desktop_tools=$desktop_tools" "legacy_desktop=$legacy_desktop" \
  "native_desktop=$native_desktop" "android=$android"
