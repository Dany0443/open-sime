# Open SIME

Open SIME is a free, independent client for `agenda.sime.md`, the national electronic school agenda in the Republic of Moldova. It provides a clearer, faster, and privacy-first interface for viewing marks, attendance, schedules, and homework.

## Who It Is For

Open SIME is designed for:

- **Students**: Middle and high school students (grades 5 to 12) who want a fast, readable way to check daily schedules, upcoming homework, and recent marks without navigating heavy web forms.
- **Parents**: Parents who want a calm, clear overview of their children's school progress, with seamless switching and strict separation between siblings under the same parent account.

The interface adheres to Material 3 design guidelines and is built to be accessible to all age groups, supporting light and dark themes, text scaling, high-contrast modes, and Romanian, Russian, and English languages.

## How It Works Under the Hood

The national school agenda portal is an Oracle APEX application. Open SIME acts as a modern front-end for this service:

- **Direct Authentication**: Users sign in directly using their existing `agenda.sime.md` credentials. The app does not maintain a central account database or custom cloud backend.
- **Native Android Client**: The Android application is written in Kotlin and Jetpack Compose. It connects directly to the school portal from the device, handling session management, HTTP handshakes, and page parsing locally.
- **Native Rust Desktop Client**: The new desktop client connects directly to the portal from a native window. It uses neither a WebView nor a local server. The published Tauri desktop builds use the web client and its bundled local engine.
- **Student Data Isolation**: For parents with multiple children, every request, cache entry, and data snapshot is strictly keyed by student identifier to ensure records from different children never cross.
- **Privacy by Design**: All student records, grades, and credentials stay entirely on the user's device. There is no telemetry, no analytics, no third-party network requests, and no intermediate proxy server.

## Platforms

- **Android**: Native application for phones and tablets.
- **Desktop**: Published desktop builds are available for Windows (x64), macOS (Universal for Intel and Apple Silicon), and Linux (x64 AppImage). The native Rust client is available for local development and testing.
- **Web**: Lightweight client that can be run locally or self-hosted on a private network.

## Run the native desktop client

From the repository root, with Rust 1.90 or newer:

```sh
cargo run --locked --manifest-path desktop/native/Cargo.toml
cargo test --locked --manifest-path desktop/native/Cargo.toml
```

From `desktop/`, `npm run dev` runs the same native app and `npm run build` builds an optimized native executable. Both commands use Cargo directly and work without installing npm dependencies.

The Linux client supports Wayland and X11. The desktop CI configuration builds the Rust client on Linux, Windows, and both macOS architectures. The native packaging scripts live in [desktop/native](desktop/native). The [Tauri build instructions](docs/desktop-builds.md) apply to the existing published desktop client.

Native executables also accept `--smoke-test`. The check renders the sign-in window, verifies empty-form validation, and opens Home with a synthetic parent account. It verifies one child's grades and timetable, switches children, and verifies the second child's data. The check uses no network, saved sessions, or preferences. Desktop Preview and Desktop Release run it on the Linux AppImage, the extracted Windows executable, and the app mounted from each macOS disk image.

For desktop testing, run **Actions → Desktop Preview → Run workflow** and leave **Build downloadable Desktop packages** enabled. Download the package for your system under **Artifacts**. Linux provides an AppImage, Windows an installer and a portable ZIP, and macOS separate DMGs for Apple Silicon and Intel. On Linux, run `chmod +x Open-SIME-Desktop-linux-x64.AppImage` after extracting the artifact.

Desktop and Android ship independently from the same repository. Find each app by name in [GitHub Releases](https://github.com/Dany0443/open-sime/releases), or see the [release guide](docs/releasing.md) for preview builds, versioning, and draft publication.

On Linux, the native client uses the system's graphics and keyboard libraries. A minimal Debian or Ubuntu X11 setup with Mesa needs these runtime packages:

```sh
sudo apt install libegl1 libgl1 libgl1-mesa-dri libxcursor1 libxi6 libxrandr2 libxkbcommon-x11-0
```

On Windows, build a portable ZIP from the repository root with PowerShell 7.

```powershell
cargo build --locked --release --manifest-path desktop/native/Cargo.toml
pwsh -File desktop/native/package-windows.ps1 desktop/native/target/release/open-sime-native.exe 'Open SIME Native.zip'
```

Extract the archive and open `Open SIME Native.exe`.

On macOS, run the following from the repository root to build a disk image for the Mac you are using.

```sh
cargo build --locked --release --manifest-path desktop/native/Cargo.toml
desktop/native/package-macos.sh desktop/native/target/release/open-sime-native "$HOME/Desktop/Open-SIME-Native.dmg"
```

For a Linux AppImage intended to run across distributions, build the release binary on the oldest distribution you plan to support. The AppImage packager uses that binary as-is, including its glibc requirements. For example, a native build made on Debian 12 can be packaged with `desktop/native/package-appimage.sh` and tested there before distributing it to users on newer systems.

## Disclaimer

This is an independent open-source project. It is not affiliated with, endorsed by, or sponsored by CTICE (Centrul Tehnologii Informaționale și Comunicaționale în Educație) or the Ministry of Education and Research of the Republic of Moldova.

## License

This project is licensed under the MIT License.
