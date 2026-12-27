# Releasing Open SIME

Desktop and Android share `main` and have independent versions and releases. You can announce both together for a major launch, and ship a fix for either app as soon as it passes review.

| App | Example tag | Version to update | Packages |
| --- | --- | --- | --- |
| Desktop | `desktop-v2.0.0` | `desktop/Cargo.toml` and the matching `Cargo.lock` | Linux x64 and ARM64 AppImages, Windows x64 and ARM64 installers and ZIPs, one universal DMG for Apple Silicon and Intel |
| Android and iOS | `android-v1.5.1` | `android/app/build.gradle.kts` and `android/multiplatform/iosApp/OpenSime.xcodeproj/project.pbxproj` | Signed APK, signed AAB and unsigned ARM64 IPA |

For Android, edit only `versionName` to match the tag. Gradle derives the APK's internal version code from it so users can install updates over their existing copy. The release workflow rejects tags older than a newer Android tag on `main`.

For iOS, set both Xcode configurations' `MARKETING_VERSION` to the same version and increment `CURRENT_PROJECT_VERSION`. Android Release runs the multiplatform checks and iPhone simulator tests before adding the IPA to the same draft. The IPA requires signing before installation. The draft job checks the app identifier and packaged version, then includes all three packages in `checksums-android.txt`.

## Build a preview

- For Desktop, open **Actions → Desktop Preview → Run workflow**. Keep **Build downloadable Desktop packages** enabled. The tested packages appear under **Artifacts** in that run.
- For Android, open **Actions → Android CI → Run workflow**. The debug APK appears under **Artifacts** after tests, lint, and the build pass.

Routine CI selects the affected projects and ends with **CI Completed**. Use that check for branch protection. Desktop CI includes the sanitized portal fixtures under Android because Rust tests read them.

## Build and review a release

1. Update the version for the app you’re releasing, commit it, and wait for **CI Completed** on `main`. For Desktop, run `cargo check --manifest-path desktop/Cargo.toml` after editing the manifest to refresh the app's entry in the lockfile.
2. Create and push the tag for that app on the tested commit. These commands tag Desktop 2.0.0 from the current commit on `main`.

   ```sh
   git tag -a desktop-v2.0.0 -m "Open SIME Desktop 2.0.0"
   git push origin refs/tags/desktop-v2.0.0
   ```

   For mobile, use `android-v1.5.1` and set both mobile versions before tagging. You can push both tags, even when they point to the same commit.
3. Open **Desktop Release** or **Android Release** in Actions. The job summary links to the draft after the packages and SHA-256 checksums are ready. Read the release notes, test the downloads, and publish the draft from GitHub when ready. Keep **Set as the latest release** unchecked for these platform releases and use their individual links when sharing downloads.

A release build uses the exact tagged commit and checks that it belongs to `main`. To retry, use **Re-run jobs** in Actions or run `gh workflow run release.yml --ref desktop-v2.0.0` for Desktop and `gh workflow run android-release.yml --ref android-v1.4.1` for Android. A draft can only accept retry assets from its original commit. Keep the source marker if you edit the draft notes. Once a release is published, fixes get a new version and tag.

### Signing and distribution

The Android release job uses the existing `ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS`, and `ANDROID_KEY_PASSWORD` secrets or their `SIME_ANDROID_*` aliases. It verifies the APK and AAB signatures before creating the draft. Share the signed APK from the GitHub release for direct installs.

The Rust Desktop drafts currently contain an unsigned Windows executable and ad-hoc-signed macOS apps. A signed Windows release and notarized Mac release require signing integration before public distribution. The legacy Tauri release history and its existing updater channel are separate from Desktop release drafts.
