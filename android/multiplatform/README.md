# Open SIME mobile migration

Run the commands below from `android/multiplatform`. This is a separate Gradle root using the
existing Android wrapper and version catalog with Kotlin 2.3.21 for the Compose Native ABI. The ordinary Android build still runs from
`android` and has no dependency on this directory.

## Android

Use a full JDK with Java 21 support, Android SDK Platform 37 and Python 3.9 or later.
Set `JAVA_HOME` and `ANDROID_HOME` in your environment. Local checks used JDK 25.

```sh
../gradlew :app:assembleDebug
python3 verify_android.py
```

The APK is `app/build/outputs/apk/debug/app-debug.apk`. It has the same application ID
as the existing debug app and installing it can replace that app. Use a disposable emulator.

The verifier builds both debug apps and their test APKs, runs unit tests and lint, compares
test inventories, checks for missing or duplicate app classes, and compares the packaged
manifest, resources, native libraries and assets byte for byte. DEX contents vary with module
boundaries. Device tests are separate. On an emulator with animations disabled, run each
suite on a fresh instance or restore a clean snapshot between runs.

```sh
(cd .. && ./gradlew :app:connectedDebugAndroidTest)
../gradlew :app:connectedDebugAndroidTest
```

### Source ownership

- `:app` keeps the entry point, login, session and portal code, settings, Android
  resources, manifest and tests from `../app`. Outputs stay under this Gradle root.
- `:shared` compiles the AndroidX Compose design system, navigation, onboarding,
  five agenda screens, profile and subject sheets in `androidMain`. These screens
  use the shipping BOM. The Compose compiler also targets iOS. Both targets compile the
  same icon vectors, translation catalog, grade labels and date formatting in commonMain.
- `commonMain` compiles the agenda repository interface, sample data, release-note
  formatter and subject details from the same source files as the shipping app.
  Edit the originals, never the generated copies.
- The agenda model is a separate port under `shared/src/commonMain`. Keep it aligned with
  `../app/src/main/java/md/sime/opensime/core/model/AgendaModels.kt` during migration.
  Android uses its original Java decimal, locale and normalization behavior. iOS uses Foundation.
- Lesson selection and timing live in `SchoolDay.kt`. The Android adapter converts
  the clock to the requested school zone before computing the elapsed time since midnight.
  The iOS sample uses its snapshot's reference date and time.
- The Android compiler uses a friend path for access to internal declarations across the
  temporary split. The shipping app remains the release source. Release signing paths
  in the experimental build resolve relative to this project root.

## iOS preview

The iOS app opens onboarding or a remembered session in Compose. The Debug launch
argument `-OfflineSamples` opens a separate SwiftUI picker for synthetic students. Home, Grades,
Timetable, Absences, Homework, profile, settings and subject details reuse Android's
screen sources. The temporary `apple-presentation.gradle.kts` adapter removes
Android-only services including the APK updater. Review those boundaries when changing
the shipping screens. The sample clock uses each student's reference values.
The live flow uses an ephemeral URLSession and optional device-only Keychain credentials.
Login uses four requests before dashboard enrichment. After validating the selected
student, the app requests up to two missing semester reports and one 21-day calendar
range using that page's own tokens. Student switches use one dashboard request plus
the same enrichment cap. No live student data is stored in the preview fixtures. The build extracts
the shared catalog from Android's `AppStrings.kt`.
The `splitStrings` task also keeps the Android exception mapper in `:app`. If the
catalog is reorganized, review the boundaries in that task.
The preview's Kotlin presentation and tests also run on the JVM through
`:shared:testAndroidHostTest`. Foundation still needs testing on an Apple simulator.
The iOS parser uses Ksoup to run the existing Jsoup selectors on Kotlin/Native.
The `apple-portal.gradle.kts` task adapts the Android parser sources and packages
sanitized fixtures only in tests. Host tests use the Android school clock and
normalizer. The simulator suite exercises the Foundation implementations.

On Linux or macOS, compile the Kotlin libraries and test sources for both Apple targets.

```sh
../gradlew :shared:compileCommonMainKotlinMetadata \
    :shared:compileTestKotlinIosArm64 :shared:compileTestKotlinIosSimulatorArm64
```

On an Apple Silicon Mac with Xcode, an iOS simulator runtime and a JDK, run
`./build_ios.sh simulator`. This runs the Kotlin simulator tests and builds the SwiftUI app.
Open `iosApp/OpenSime.xcodeproj` and run the shared `OpenSime` scheme to interact with it.
The Xcode build phase calls Kotlin's
[direct integration task](https://kotlinlang.org/docs/multiplatform/multiplatform-direct-integration.html)
before compiling Swift.

### Verify on a Mac

Run `./build_ios.sh check` on Apple Silicon. This runs the Kotlin simulator tests, opens
the SwiftUI app in an Xcode UI test, and verifies that two students see different teachers
for the same subject. It then checks the ARM64 device archive and packages
`build/ios/OpenSime-unsigned.ipa` for inspection. Installation requires signing.
Set `IOS_DESTINATION` to an installed simulator destination if the default iPhone 16 is
unavailable. Use `xcrun simctl list devices available` to find one.

The manual [Mobile multiplatform checks](../../.github/workflows/multiplatform.yml)
workflow runs the Android comparison before the Mac check. It uses Xcode 26.0.1 and the
iPhone 16 simulator on iOS 18.5 from the
[macOS 15 runner image](https://github.com/actions/runner-images/blob/main/images/macos/macos-15-arm64-Readme.md).
The workflow needs no signing secrets and retains the unsigned IPA as a build artifact for seven days. Device tests for
Android still run separately.

### Export an IPA

To export a signed IPA on a configured Mac, set `DEVELOPMENT_TEAM` and set
`EXPORT_OPTIONS_PLIST` to an absolute path to a local Xcode export options file
configured for local export. Set `PRODUCT_BUNDLE_IDENTIFIER` if your provisioning profile
uses a different identifier from `md.sime.opensime.preview`. Keep signing materials outside
the repository. Run `./build_ios.sh ipa`. Each export gets its own folder below
`build/ios/export/`. The script checks the app executable, Info.plist and signature
resources in the archive and prints the resulting IPA path. The IPA contains only
the offline preview.
