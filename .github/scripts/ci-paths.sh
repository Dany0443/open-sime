#!/usr/bin/env bash
set -euo pipefail

web=false
wrapper_tools=false
wrapper=false
desktop=false
android=false

# A manual run or a push without a usable before-commit checks everything.
if [[ ${1:-} == --all || -z ${1:-} ]] || ! git cat-file -e "$1^{commit}" 2>/dev/null; then
  web=true
  wrapper_tools=true
  wrapper=true
  desktop=true
  android=true
else
  paths=$(mktemp)
  trap 'unlink "$paths"' EXIT
  git diff --no-renames --name-only -z "$1" HEAD -- > "$paths"
  while IFS= read -r -d '' file; do
    case "$file" in
      web/tauri/tests/*) wrapper_tools=true ;;
      web/tauri/*) wrapper=true; wrapper_tools=true ;;
      web/*) web=true; wrapper_tools=true ;;
      desktop/*) desktop=true ;;
      android/app/src/test/resources/fixtures/portal/*) android=true; desktop=true ;;
      android/*) android=true ;;
      .github/workflows/android-ci.yml|.github/workflows/android-release.yml)
        android=true; wrapper_tools=true ;;
      .github/workflows/desktop.yml|.github/workflows/release.yml)
        desktop=true; wrapper_tools=true ;;
      .github/scripts/release.sh) desktop=true; android=true; wrapper_tools=true ;;
      LICENSE) desktop=true ;;
      .github/workflows/ci.yml|.github/scripts/ci-paths.sh)
        web=true; wrapper_tools=true; wrapper=true; desktop=true; android=true ;;
      .github/*) wrapper_tools=true ;;
    esac
  done < "$paths"
fi

printf '%s\n' "web=$web" "wrapper_tools=$wrapper_tools" "wrapper=$wrapper" \
  "desktop=$desktop" "android=$android"
