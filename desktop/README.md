# Open SIME Desktop

Open SIME Native is the Rust desktop app for Linux, Windows, and macOS. It uses egui to draw the window, menus, and school agenda.

## How it works

When you sign in, the app connects directly to [the SIME portal](https://agenda.sime.md) over HTTPS. A background worker reads and parses the portal while the window stays responsive. It runs requests one at a time because the portal keeps track of one selected child per session.

The app checks which child each response belongs to before showing it. When a parent switches children, the app loads that child’s data or shows what it already verified for them. While the app is open, a failed refresh can fall back to the last verified data in memory.

If you choose to stay signed in, the app saves an encrypted session on your device and keeps the encryption key in your system’s credential store. It checks the session with SIME again the next time you open the app.

## Run it

From this folder, with Rust 1.90 or newer:

```sh
cargo run --locked --manifest-path native/Cargo.toml
cargo test --locked --manifest-path native/Cargo.toml
```

The Rust app lives in [`native/`](native/). The earlier WebView build is in [`src-tauri/`](src-tauri/).

## Windows updates

Run the new installer over your existing Open SIME Native installation. Close the app before running Setup. The installer reuses the same location, creates shortcuts in the Start menu and on the Desktop, and keeps your local settings and saved session.
