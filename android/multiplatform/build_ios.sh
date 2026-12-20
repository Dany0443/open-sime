#!/bin/bash
set -euo pipefail

if ! command -v xcodebuild >/dev/null; then
    echo "Building the iOS host requires macOS and Xcode." >&2
    exit 1
fi

cd "$(dirname "$0")"
out="$PWD/build/ios"
app=(-project iosApp/OpenSime.xcodeproj -scheme OpenSime -derivedDataPath "$out/DerivedData")

case "${1:-simulator}" in
    simulator)
        ../gradlew :shared:iosSimulatorArm64Test
        xcodebuild "${app[@]}" -configuration Debug -destination 'generic/platform=iOS Simulator' \
            ARCHS=arm64 CODE_SIGNING_ALLOWED=NO build
        ;;
    ipa)
        : "${DEVELOPMENT_TEAM:?Set the Apple developer team identifier}"
        : "${EXPORT_OPTIONS_PLIST:?Set the absolute path to your local export options plist}"
        test -f "$EXPORT_OPTIONS_PLIST" || { echo "Missing export options plist" >&2; exit 1; }
        archive="$out/OpenSime.xcarchive"
        xcodebuild "${app[@]}" -configuration Release -destination 'generic/platform=iOS' \
            -archivePath "$archive" DEVELOPMENT_TEAM="$DEVELOPMENT_TEAM" \
            PRODUCT_BUNDLE_IDENTIFIER="${PRODUCT_BUNDLE_IDENTIFIER:-md.sime.opensime.preview}" archive
        xcodebuild -exportArchive -archivePath "$archive" -exportPath "$out/export" \
            -exportOptionsPlist "$EXPORT_OPTIONS_PLIST"
        ;;
    *)
        echo "Usage: $0 [simulator|ipa]" >&2
        exit 2
        ;;
esac
