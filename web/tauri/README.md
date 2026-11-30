# Open SIME web wrapper

This Tauri app opens the web interface in a desktop window. In development it
runs the parent web app. Packaged builds start a bundled, loopback-only server.

From this folder, with the Tauri system prerequisites installed:

```sh
npm ci --prefix ..
npm ci
npm run tauri:dev
```

Run `npm run check` and `npm test` to verify the wrapper. Run
`npm run tauri:build` to package it with the sidecar.

The separate [desktop app](../../desktop) has its own Cargo build and release
workflow. See the [wrapper build guide](../../docs/desktop-builds.md) for details.
