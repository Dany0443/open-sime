#!/bin/bash
set -euo pipefail

if ! command -v xcodebuild >/dev/null; then
    echo "Building the iOS host requires macOS and Xcode." >&2
    exit 1
fi

cd "$(dirname "$0")"
out="$PWD/build/ios"
app=(-project iosApp/OpenSime.xcodeproj -scheme OpenSime -derivedDataPath "$out/DerivedData")

device_archive() {
    local archive="$1"
    shift
    xcodebuild "${app[@]}" -configuration Release -destination 'generic/platform=iOS' \
        -archivePath "$archive" "$@" archive
    local executable="$archive/Products/Applications/OpenSime.app/OpenSime"
    test -x "$executable" || { echo "Missing archived iPhone executable" >&2; exit 1; }
    xcrun lipo "$executable" -verify_arch arm64
}

case "${1:-simulator}" in
    simulator)
        ../gradlew :shared:iosSimulatorArm64Test
        xcodebuild "${app[@]}" -configuration Debug -destination 'generic/platform=iOS Simulator' \
            ARCHS=arm64 CODE_SIGNING_ALLOWED=NO build
        ;;
    check)
        ../gradlew :shared:iosSimulatorArm64Test
        destinations=(-destination "${IOS_DESTINATION:-platform=iOS Simulator,name=iPhone 16,OS=latest}")
        if [[ -n "${IOS_COMPACT_DESTINATION:-}" ]]; then
            destinations+=(-destination "$IOS_COMPACT_DESTINATION")
        fi
        xcodebuild "${app[@]}" -configuration Debug "${destinations[@]}" \
            -maximum-concurrent-test-simulator-destinations 1 -parallel-testing-enabled NO test
        device_archive "$out/Unsigned.xcarchive" CODE_SIGNING_ALLOWED=NO
        # Exercise the IPA layout on CI without an Apple signing identity.
        stage=$(mktemp -d "$out/unsigned.XXXXXX")
        mkdir "$stage/Payload"
        ditto "$out/Unsigned.xcarchive/Products/Applications/OpenSime.app" "$stage/Payload/OpenSime.app"
        ditto -c -k --keepParent "$stage/Payload" "$stage/OpenSime-unsigned.ipa"
        unzip -tqq "$stage/OpenSime-unsigned.ipa" 'Payload/OpenSime.app/Info.plist' 'Payload/OpenSime.app/OpenSime'
        mv "$stage/OpenSime-unsigned.ipa" "$out/OpenSime-unsigned.ipa"
        ;;
    ipa)
        : "${DEVELOPMENT_TEAM:?Set the Apple developer team identifier}"
        : "${EXPORT_OPTIONS_PLIST:?Set the absolute path to your local export options plist}"
        test -f "$EXPORT_OPTIONS_PLIST" || { echo "Missing export options plist" >&2; exit 1; }
        plutil -lint "$EXPORT_OPTIONS_PLIST" >/dev/null
        destination=$(plutil -extract destination raw -o - "$EXPORT_OPTIONS_PLIST" 2>/dev/null || true)
        if [[ "$destination" == upload ]]; then
            echo "Choose local export in the export options plist to generate an IPA." >&2
            exit 1
        fi
        archive="$out/OpenSime.xcarchive"
        device_archive "$archive" DEVELOPMENT_TEAM="$DEVELOPMENT_TEAM" \
            PRODUCT_BUNDLE_IDENTIFIER="${PRODUCT_BUNDLE_IDENTIFIER:-md.sime.opensime.preview}"
        # Never mistake a previous export for the output of this build.
        mkdir -p "$out/export"
        export_dir=$(mktemp -d "$out/export/build.XXXXXX")
        xcodebuild -exportArchive -archivePath "$archive" -exportPath "$export_dir" \
            -exportOptionsPlist "$EXPORT_OPTIONS_PLIST"
        for ipa in "$export_dir"/*.ipa; do
            test -s "$ipa" || { echo "Xcode produced no IPA" >&2; exit 1; }
            unzip -tqq "$ipa" 'Payload/*.app/Info.plist' 'Payload/*.app/OpenSime' \
                'Payload/*.app/_CodeSignature/CodeResources'
            echo "IPA written to $ipa"
        done
        ;;
    *)
        echo "Usage: $0 [simulator|check|ipa]" >&2
        exit 2
        ;;
esac
