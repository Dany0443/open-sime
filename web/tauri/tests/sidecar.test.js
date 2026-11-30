import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import fs from "node:fs";
import http from "node:http";
import os from "node:os";
import path from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import {
  APP_IDENTIFIER,
  DEFAULT_DEV_PORT,
  DEFAULT_PROD_PORT,
  getRememberKeyPath,
  getRememberStorePath,
  isProductionSidecar,
  resolveDataDir,
} from "../../server.js";
import {
  buildSidecar,
  getLinuxRealBinaryPath,
  getSidecarOutputPath,
  LINUX_LAUNCHER_SCRIPT,
  resolveTargetTriple,
} from "../scripts/build-sidecar.mjs";
import { computeSha256 } from "../scripts/verify-appimage.mjs";
import {
  cleanStaleArtifacts,
  getStandardArtifactName,
  resolvePlatform,
} from "../scripts/stage-release-artifact.mjs";
import { readProjectVersions, validateVersions, parseCliArgs } from "../scripts/check-versions.mjs";
import { validateReleaseSecrets } from "../scripts/check-release-secrets.mjs";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const DESKTOP_ROOT = path.resolve(__dirname, "..");
const WEB_ROOT = path.resolve(DESKTOP_ROOT, "..");
const SERVER_JS = path.join(WEB_ROOT, "server.js");

test("Sidecar Build Script: target triple resolution and binary naming across all supported platforms", () => {
  assert.equal(
    resolveTargetTriple(["node", "build-sidecar.mjs", "--target", "x86_64-pc-windows-msvc"], {}),
    "x86_64-pc-windows-msvc"
  );
  assert.equal(
    resolveTargetTriple(["node", "build-sidecar.mjs", "--target=universal-apple-darwin"], {}),
    "universal-apple-darwin"
  );
  assert.equal(
    resolveTargetTriple(["node", "build-sidecar.mjs", "--target=aarch64-apple-darwin"], {}),
    "aarch64-apple-darwin"
  );
  assert.equal(
    resolveTargetTriple(["node", "build-sidecar.mjs"], { TAURI_ENV_TARGET_TRIPLE: "x86_64-apple-darwin" }),
    "x86_64-apple-darwin"
  );
  assert.equal(
    resolveTargetTriple(["node", "build-sidecar.mjs"], { CARGO_BUILD_TARGET: "x86_64-unknown-linux-gnu" }),
    "x86_64-unknown-linux-gnu"
  );

  assert.ok(
    getSidecarOutputPath("x86_64-pc-windows-msvc").endsWith(
      path.join("src-tauri", "binaries", "open-sime-server-x86_64-pc-windows-msvc.exe")
    )
  );
  assert.ok(
    getSidecarOutputPath("x86_64-apple-darwin").endsWith(
      path.join("src-tauri", "binaries", "open-sime-server-x86_64-apple-darwin")
    )
  );
  assert.ok(
    getSidecarOutputPath("universal-apple-darwin").endsWith(
      path.join("src-tauri", "binaries", "open-sime-server-universal-apple-darwin")
    )
  );
  assert.ok(
    getSidecarOutputPath("aarch64-apple-darwin").endsWith(
      path.join("src-tauri", "binaries", "open-sime-server-aarch64-apple-darwin")
    )
  );
  assert.ok(
    getSidecarOutputPath("x86_64-unknown-linux-gnu").endsWith(
      path.join("src-tauri", "binaries", "open-sime-server-x86_64-unknown-linux-gnu")
    )
  );
  assert.ok(
    getLinuxRealBinaryPath("x86_64-unknown-linux-gnu").endsWith(
      path.join("src-tauri", "binaries", "open-sime-server-real-x86_64-unknown-linux-gnu")
    )
  );
  assert.ok(LINUX_LAUNCHER_SCRIPT.includes("/usr/share/open-sime/open-sime-server"));
  assert.ok(LINUX_LAUNCHER_SCRIPT.includes("open-sime-server-real"));
  assert.throws(() => getSidecarOutputPath("invalid-target-triple"), /Unsupported Rust target triple/);
});

test("AppImage Verification Helper: computeSha256 and checksum calculation", () => {
  const tmpFile = path.join(os.tmpdir(), `test-sha-${Date.now()}.txt`);
  fs.writeFileSync(tmpFile, "open-sime-sha-test-content", "utf8");
  try {
    const hash = computeSha256(tmpFile);
    assert.equal(typeof hash, "string");
    assert.equal(hash.length, 64);
    // SHA256 of "open-sime-sha-test-content"
    assert.equal(hash, "1a34f6d7db2b20b82dc5aceecdfe58353d37316203b42a063750cbcd3024e3d1");
  } finally {
    fs.rmSync(tmpFile, { force: true });
  }
});

test("Version Consistency: package.json, tauri.conf.json, and Cargo.toml versions match and CLI validation works", () => {
  const versions = readProjectVersions(DESKTOP_ROOT);
  assert.ok(versions.desktopPackageJson, "web/tauri/package.json version must be present");
  assert.equal(versions.desktopPackageJson, versions.tauriConf, "tauri.conf.json version must match package.json");
  assert.equal(versions.desktopPackageJson, versions.cargoToml, "Cargo.toml version must match package.json");

  // Validating matching version succeeds
  const res = validateVersions({ desktopRoot: DESKTOP_ROOT, tag: `v${versions.packageJson}` });
  assert.equal(res.version, versions.packageJson);

  // Mismatch with tag or expected version throws
  assert.throws(
    () => validateVersions({ desktopRoot: DESKTOP_ROOT, tag: "v999.0.0" }),
    /does not match expected version/
  );
  assert.throws(
    () => validateVersions({ desktopRoot: DESKTOP_ROOT, expectedVersion: "0.0.1" }),
    /does not match expected version/
  );

  // CLI argument parsing
  assert.deepEqual(parseCliArgs(["node", "check.js", "--tag", "v1.2.3"]), { tag: "v1.2.3" });
  assert.deepEqual(parseCliArgs(["node", "check.js", "--tag=v1.2.3"]), { tag: "v1.2.3" });
  assert.deepEqual(parseCliArgs(["node", "check.js", "--expected", "1.2.3"]), { expectedVersion: "1.2.3" });
  assert.deepEqual(parseCliArgs(["node", "check.js", "--expected=1.2.3"]), { expectedVersion: "1.2.3" });
});

test("Sidecar Storage: OS application-data directory resolution for remember-tokens and keys", () => {
  assert.equal(APP_IDENTIFIER, "md.sime.opensime");
  assert.equal(DEFAULT_DEV_PORT, 3000);
  assert.equal(DEFAULT_PROD_PORT, 17321);

  assert.equal(isProductionSidecar(["node", "server.js"], {}), false);
  assert.equal(isProductionSidecar(["node", "server.js", "--production"], {}), true);
  assert.equal(isProductionSidecar(["node", "server.js"], { SIME_DESKTOP_PRODUCTION: "1" }), true);

  // Dev mode uses local data/ directory
  const devDataDir = resolveDataDir({}, "win32", ["node", "server.js"]);
  assert.equal(devDataDir, path.join(WEB_ROOT, "data"));

  // Explicit SIME_DATA_DIR override wins
  const customDir = path.join(os.tmpdir(), "custom-open-sime-data");
  assert.equal(resolveDataDir({ SIME_DATA_DIR: customDir }, "win32", ["node", "server.js", "--production"]), customDir);

  // Production mode uses OS app-data directories
  const winAppData = path.join("C:", "Users", "TestUser", "AppData", "Roaming");
  assert.equal(
    resolveDataDir({ APPDATA: winAppData }, "win32", ["node", "server.js", "--production"]),
    path.join(winAppData, "md.sime.opensime")
  );
  assert.equal(
    getRememberStorePath({ APPDATA: winAppData }, "win32", ["node", "server.js", "--production"]),
    path.join(winAppData, "md.sime.opensime", "remember-tokens.json")
  );
  assert.equal(
    getRememberKeyPath({ APPDATA: winAppData }, "win32", ["node", "server.js", "--production"]),
    path.join(winAppData, "md.sime.opensime", "remember-secret.key")
  );

  const macDataDir = resolveDataDir({}, "darwin", ["node", "server.js", "--production"]);
  assert.ok(macDataDir.endsWith(path.join("Library", "Application Support", "md.sime.opensime")));

  const linuxXdg = "/home/testuser/.local/share";
  assert.equal(
    resolveDataDir({ XDG_DATA_HOME: linuxXdg }, "linux", ["node", "server.js", "--production"]),
    path.join(linuxXdg, "md.sime.opensime")
  );
});

test("Sidecar Runtime: readiness handshake, loopback-only enforcement, port conflict detection, and clean stdin shutdown", async () => {
  const tmpDataDir = fs.mkdtempSync(path.join(os.tmpdir(), "sime-sidecar-runtime-"));

  // Allocate an available ephemeral port first
  const probe = http.createServer();
  await new Promise((r) => probe.listen(0, "127.0.0.1", r));
  const testPort = probe.address().port;
  await new Promise((r) => probe.close(r));

  try {
    // 1. Rejects non-loopback 0.0.0.0 in production mode
    const badHostProc = spawn(
      process.execPath,
      [SERVER_JS, "--production", "--host", "0.0.0.0", "--port", String(testPort)],
      {
        cwd: tmpDataDir,
        env: { ...process.env, SIME_DATA_DIR: tmpDataDir },
        stdio: ["pipe", "pipe", "pipe"],
      }
    );
    let badStderr = "";
    badHostProc.stderr.on("data", (d) => {
      badStderr += d.toString("utf8");
    });
    const badExitCode = await new Promise((r) => badHostProc.on("exit", r));
    assert.notEqual(badExitCode, 0, "Binding to 0.0.0.0 in production mode must fail");
    assert.ok(badStderr.includes("INVALID_HOST"), "Must emit INVALID_HOST error on non-loopback bind");

    // 2. Starts cleanly on 127.0.0.1, emits SIME_SIDECAR_READY, serves UI & API from isolated cwd
    const instanceId = "test-instance-nonce-42";
    const child = spawn(
      process.execPath,
      [SERVER_JS, "--production", "--watch-stdin", "--host", "127.0.0.1", "--port", String(testPort)],
      {
        cwd: tmpDataDir,
        env: {
          ...process.env,
          SIME_DATA_DIR: tmpDataDir,
          SIME_INSTANCE_ID: instanceId,
        },
        stdio: ["pipe", "pipe", "pipe"],
      }
    );

    const readyPayload = await new Promise((resolve, reject) => {
      const timer = setTimeout(() => reject(new Error("Timed out waiting for SIME_SIDECAR_READY")), 8000);
      let stdoutBuf = "";
      child.stdout.on("data", (chunk) => {
        stdoutBuf += chunk.toString("utf8");
        for (const line of stdoutBuf.split(/\r?\n/)) {
          if (line.startsWith("SIME_SIDECAR_READY ")) {
            clearTimeout(timer);
            resolve(JSON.parse(line.slice("SIME_SIDECAR_READY ".length)));
          }
        }
      });
      child.on("exit", (code) => {
        clearTimeout(timer);
        reject(new Error(`Sidecar exited prematurely with code ${code}`));
      });
    });

    assert.equal(readyPayload.host, "127.0.0.1");
    assert.equal(readyPayload.port, testPort);
    assert.equal(readyPayload.url, `http://127.0.0.1:${testPort}`);
    assert.equal(readyPayload.instanceId, instanceId);

    const healthRes = await fetch(`${readyPayload.url}/api/health`);
    assert.equal(healthRes.status, 200);
    const health = await healthRes.json();
    assert.equal(health.ok, true);
    assert.equal(health.instanceId, instanceId);

    const htmlRes = await fetch(`${readyPayload.url}/`);
    assert.equal(htmlRes.status, 200);
    const html = await htmlRes.text();
    assert.ok(html.includes("<title>Open SIME</title>"));

    // 3. Port conflict detection: a second sidecar on the same port must fail with EADDRINUSE and exit non-zero
    const conflictProc = spawn(
      process.execPath,
      [SERVER_JS, "--production", "--host", "127.0.0.1", "--port", String(testPort)],
      {
        cwd: tmpDataDir,
        env: { ...process.env, SIME_DATA_DIR: tmpDataDir },
        stdio: ["pipe", "pipe", "pipe"],
      }
    );
    let conflictStderr = "";
    conflictProc.stderr.on("data", (d) => {
      conflictStderr += d.toString("utf8");
    });
    const conflictExitCode = await new Promise((r) => conflictProc.on("exit", r));
    assert.notEqual(conflictExitCode, 0, "Port conflict must exit with non-zero code");
    assert.ok(conflictStderr.includes("EADDRINUSE"), `Expected EADDRINUSE in stderr, got: ${conflictStderr}`);

    // 4. Clean shutdown when stdin closes
    const exitPromise = new Promise((r) => child.on("exit", r));
    child.stdin.end();
    const exitCode = await exitPromise;
    assert.equal(exitCode, 0, "Sidecar must exit cleanly with code 0 when stdin closes");
  } finally {
    fs.rmSync(tmpDataDir, { recursive: true, force: true });
  }
});

test("Packaged Sidecar Binary: runs standalone without Node.js in PATH and serves embedded assets", async (t) => {
  if (process.platform !== "win32" || process.arch !== "x64") {
    t.skip("Standalone Windows x64 binary execution test only runs on win32-x64 host");
    return;
  }

  const exePath = getSidecarOutputPath("x86_64-pc-windows-msvc");
  if (!fs.existsSync(exePath)) {
    await buildSidecar({ targetTriple: "x86_64-pc-windows-msvc" });
  }
  assert.ok(fs.existsSync(exePath), "Compiled Windows x64 sidecar binary must exist");

  // Verify stamped PE VersionInfo metadata for Task Manager grouping
  const ResEdit = await import("resedit");
  const exeBuf = fs.readFileSync(exePath);
  const pe = ResEdit.NtExecutable.from(exeBuf);
  const peRes = ResEdit.NtExecutableResource.from(pe);
  const viList = ResEdit.Resource.VersionInfo.fromEntries(peRes.entries);
  assert.ok(viList.length > 0, "Windows executable must contain VersionInfo resource");
  const vi = viList[0];
  const lang = vi.getAllLanguagesForStringValues()[0];
  const strings = vi.getStringValues(lang);
  assert.equal(strings.ProductName, "Open SIME", "ProductName must match Open SIME for Task Manager grouping");
  assert.equal(strings.FileDescription, "Open SIME Backend", "FileDescription must be Open SIME Backend");
  assert.equal(strings.CompanyName, "Open SIME Contributors", "CompanyName must be Open SIME Contributors");

  const emptyWorkDir = fs.mkdtempSync(path.join(os.tmpdir(), "sime-exe-workdir-"));
  const fakeAppData = fs.mkdtempSync(path.join(os.tmpdir(), "sime-exe-appdata-"));

  const probe = http.createServer();
  await new Promise((r) => probe.listen(0, "127.0.0.1", r));
  const testPort = probe.address().port;
  await new Promise((r) => probe.close(r));

  try {
    const child = spawn(
      exePath,
      ["--production", "--watch-stdin", "--host", "127.0.0.1", "--port", String(testPort)],
      {
        cwd: emptyWorkDir,
        env: {
          SystemRoot: process.env.SystemRoot || "C:\\Windows",
          PATH: "",
          APPDATA: fakeAppData,
          SIME_INSTANCE_ID: "exe-standalone-nonce",
        },
        stdio: ["pipe", "pipe", "pipe"],
      }
    );

    const ready = await new Promise((resolve, reject) => {
      const timer = setTimeout(() => reject(new Error("Standalone binary startup timeout")), 8000);
      let buf = "";
      child.stdout.on("data", (chunk) => {
        buf += chunk.toString("utf8");
        for (const line of buf.split(/\r?\n/)) {
          if (line.startsWith("SIME_SIDECAR_READY ")) {
            clearTimeout(timer);
            resolve(JSON.parse(line.slice("SIME_SIDECAR_READY ".length)));
          }
        }
      });
      child.on("exit", (code) => {
        clearTimeout(timer);
        reject(new Error(`Standalone binary exited early with code ${code}`));
      });
    });

    assert.equal(ready.port, testPort);
    assert.equal(ready.instanceId, "exe-standalone-nonce");

    // Verify embedded assets are served even from an empty working directory with PATH=""
    for (const assetPath of [
      "/",
      "/sw.js",
      "/public/app.js",
      "/public/strings.js",
      "/public/style.css",
      "/public/manifest.json",
      "/public/assets/favicon.svg",
      "/api/auth/config",
      "/api/health",
    ]) {
      const res = await fetch(`${ready.url}${assetPath}`);
      assert.equal(res.status, 200, `Packaged sidecar must serve ${assetPath} with status 200`);
    }

    const exitPromise = new Promise((r) => child.on("exit", r));
    child.stdin.end();
    const exitCode = await exitPromise;
    assert.equal(exitCode, 0);
  } finally {
    fs.rmSync(emptyWorkDir, { recursive: true, force: true });
    fs.rmSync(fakeAppData, { recursive: true, force: true });
  }
});

test("Release Secrets: validateReleaseSecrets validates required signing secrets", () => {
  // 1. Empty environment marks platforms as unconfigured (optional signing) and succeeds
  const emptyRes = validateReleaseSecrets({});
  assert.equal(emptyRes.valid, true);
  assert.equal(emptyRes.errors.length, 0);
  assert.equal(emptyRes.sign_windows, false);
  assert.equal(emptyRes.sign_macos, false);
  assert.equal(emptyRes.sign_linux, false);
  assert.equal(emptyRes.sign_checksums, false);
  assert.equal(emptyRes.sign_android, false);

  // 2. Partial configuration fails fast with error messages
  const partialWin = validateReleaseSecrets({ WINDOWS_CERTIFICATE: "cert-only" });
  assert.equal(partialWin.valid, false);
  assert.ok(partialWin.errors.some((e) => e.includes("WINDOWS_CERTIFICATE_PASSWORD")));

  const partialMac = validateReleaseSecrets({
    APPLE_CERTIFICATE: "cert",
    APPLE_CERTIFICATE_PASSWORD: "pwd",
  });
  assert.equal(partialMac.valid, false);
  assert.ok(partialMac.errors.some((e) => e.includes("APPLE_SIGNING_IDENTITY")));

  const partialAndroid = validateReleaseSecrets({ ANDROID_KEYSTORE_BASE64: "dummy" });
  assert.equal(partialAndroid.valid, false);
  assert.ok(partialAndroid.errors.some((e) => e.includes("ANDROID_KEYSTORE_PASSWORD")));

  // 3. Full valid environment passes and enables signing
  const validEnv = {
    WINDOWS_CERTIFICATE: "base64-dummy-pfx",
    WINDOWS_CERTIFICATE_PASSWORD: "secret-password",
    APPLE_CERTIFICATE: "base64-dummy-p12",
    APPLE_CERTIFICATE_PASSWORD: "cert-password",
    APPLE_SIGNING_IDENTITY: "Developer ID Application: Open SIME (TEAM123456)",
    APPLE_TEAM_ID: "TEAM123456",
    APPLE_API_KEY: "KEY12345",
    APPLE_API_ISSUER: "uuid-issuer-here",
    APPLE_API_KEY_BASE64: "base64-dummy-p8",
    LINUX_GPG_PRIVATE_KEY: "-----BEGIN PGP PRIVATE KEY BLOCK-----...",
    LINUX_GPG_PASSPHRASE: "gpg-passphrase",
    RELEASE_GPG_PRIVATE_KEY: "-----BEGIN PGP PRIVATE KEY BLOCK-----...",
    RELEASE_GPG_PASSPHRASE: "gpg-passphrase",
    ANDROID_KEYSTORE_BASE64: "base64-dummy-keystore",
    ANDROID_KEYSTORE_PASSWORD: "android-store-pass",
    ANDROID_KEY_ALIAS: "key-alias",
    ANDROID_KEY_PASSWORD: "key-password",
  };
  const validRes = validateReleaseSecrets(validEnv);
  assert.equal(validRes.valid, true);
  assert.equal(validRes.errors.length, 0);
  assert.equal(validRes.sign_windows, true);
  assert.equal(validRes.sign_macos, true);
  assert.equal(validRes.sign_linux, true);
  assert.equal(validRes.sign_checksums, true);
  assert.equal(validRes.sign_android, true);

  // 4. Apple ID fallback for notarization works
  const appleIdEnv = {
    ...validEnv,
    APPLE_API_KEY: "",
    APPLE_API_ISSUER: "",
    APPLE_API_KEY_BASE64: "",
    APPLE_ID: "developer@example.com",
    APPLE_PASSWORD: "app-specific-pwd",
  };
  const appleIdRes = validateReleaseSecrets(appleIdEnv);
  assert.equal(appleIdRes.valid, true);
  assert.equal(appleIdRes.errors.length, 0);
  assert.equal(appleIdRes.sign_macos, true);
});

test("Artifact Naming and Staging: exact output filenames, version interpolation, and stale artifact cleanup", () => {
  // 1. Exact naming convention per user requirements
  assert.equal(getStandardArtifactName("windows", "1.2.3"), "Open-SIME-installer-v1.2.3.exe");
  assert.equal(getStandardArtifactName("win32", "1.2.3"), "Open-SIME-installer-v1.2.3.exe");
  assert.equal(getStandardArtifactName("x86_64-pc-windows-msvc", "1.2.3"), "Open-SIME-installer-v1.2.3.exe");

  assert.equal(getStandardArtifactName("macos", "1.2.3"), "Open-SIME-v1.2.3.dmg");
  assert.equal(getStandardArtifactName("darwin", "1.2.3"), "Open-SIME-v1.2.3.dmg");
  assert.equal(getStandardArtifactName("aarch64-apple-darwin", "1.2.3"), "Open-SIME-v1.2.3.dmg");
  assert.equal(getStandardArtifactName("x86_64-apple-darwin", "1.2.3"), "Open-SIME-v1.2.3.dmg");
  assert.equal(getStandardArtifactName("universal-apple-darwin", "1.2.3"), "Open-SIME-v1.2.3.dmg");

  assert.equal(getStandardArtifactName("linux", "1.2.3"), "Open-SIME-v1.2.3.AppImage");
  assert.equal(getStandardArtifactName("x86_64-unknown-linux-gnu", "1.2.3"), "Open-SIME-v1.2.3.AppImage");

  // Handles 'v'-prefixed versions identically
  assert.equal(getStandardArtifactName("windows", "v2.0.0"), "Open-SIME-installer-v2.0.0.exe");
  assert.equal(getStandardArtifactName("macos", "v2.0.0"), "Open-SIME-v2.0.0.dmg");
  assert.equal(getStandardArtifactName("linux", "v2.0.0"), "Open-SIME-v2.0.0.AppImage");

  // Canonical current project version
  const { version } = validateVersions({ desktopRoot: DESKTOP_ROOT });
  assert.equal(getStandardArtifactName("windows", version), `Open-SIME-installer-v${version}.exe`);
  assert.equal(getStandardArtifactName("macos", version), `Open-SIME-v${version}.dmg`);
  assert.equal(getStandardArtifactName("linux", version), `Open-SIME-v${version}.AppImage`);

  // Stale artifact cleanup
  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), "sime-stage-test-"));
  try {
    fs.writeFileSync(path.join(tmpDir, "Open-SIME-linux-x64.AppImage"), "old");
    fs.writeFileSync(path.join(tmpDir, "Open-SIME-windows-x64-setup.exe"), "old");
    fs.writeFileSync(path.join(tmpDir, "Open-SIME-linux-x64.deb"), "old-deb");
    fs.writeFileSync(path.join(tmpDir, "Open-SIME-v0.9.0.AppImage"), "old");
    fs.writeFileSync(path.join(tmpDir, `Open-SIME-v${version}.AppImage`), "keep");
    fs.writeFileSync(path.join(tmpDir, "unrelated-file.txt"), "keep-unrelated");

    const removed = cleanStaleArtifacts(tmpDir, `Open-SIME-v${version}.AppImage`);
    assert.equal(removed.length, 4);
    assert.ok(fs.existsSync(path.join(tmpDir, `Open-SIME-v${version}.AppImage`)));
    assert.ok(fs.existsSync(path.join(tmpDir, "unrelated-file.txt")));
    assert.ok(!fs.existsSync(path.join(tmpDir, "Open-SIME-linux-x64.AppImage")));
    assert.ok(!fs.existsSync(path.join(tmpDir, "Open-SIME-linux-x64.deb")));
  } finally {
    fs.rmSync(tmpDir, { recursive: true, force: true });
  }
});


test("Tauri wrapper keeps its configuration, sidecar, capabilities, and icons together", () => {
  const pkg = JSON.parse(fs.readFileSync(path.join(DESKTOP_ROOT, "package.json"), "utf8"));
  assert.equal(pkg.scripts["sidecar:build"], "node scripts/build-sidecar.mjs");
  assert.equal(pkg.scripts.tauri, "tauri");
  assert.equal(pkg.scripts["tauri:dev"], "tauri dev");
  assert.equal(pkg.scripts["tauri:build"], "tauri build");
  assert.ok(pkg.devDependencies["@tauri-apps/cli"], "Must include @tauri-apps/cli v2 in devDependencies");
  assert.equal(pkg.devDependencies["@tauri-apps/plugin-shell"], undefined, "Must NOT include unused @tauri-apps/plugin-shell");

  const tauriConf = JSON.parse(fs.readFileSync(path.join(DESKTOP_ROOT, "src-tauri/tauri.conf.json"), "utf8"));
  assert.equal(tauriConf.productName, "Open SIME");
  assert.equal(tauriConf.identifier, "md.sime.opensime");
  assert.equal(tauriConf.build.beforeDevCommand, "npm run start --prefix ..");
  assert.equal(tauriConf.build.devUrl, "http://127.0.0.1:3000");
  assert.equal(tauriConf.build.beforeBuildCommand, "npm run sidecar:build");
  assert.equal(tauriConf.build.frontendDist, "../dist-tauri");
  assert.equal(tauriConf.app.windows[0].title, "Open SIME");
  assert.equal(tauriConf.app.windows[0].label, "main");
  assert.equal(tauriConf.app.windows[0].visible, false, "Window starts hidden to prevent cold-start white flash");
  assert.ok(tauriConf.app.windows[0].width >= 800);
  assert.ok(tauriConf.app.windows[0].height >= 600);
  assert.equal(tauriConf.bundle.active, true);
  assert.deepEqual(tauriConf.bundle.externalBin, ["binaries/open-sime-server"]);
  assert.equal(
    tauriConf.app?.security?.csp,
    "default-src 'self'; connect-src 'self' http://127.0.0.1:17321 http://127.0.0.1:3000 ipc: http://ipc.localhost; style-src 'self'; img-src 'self' data:; font-src 'self'; script-src 'self'"
  );

  const cap = JSON.parse(fs.readFileSync(path.join(DESKTOP_ROOT, "src-tauri/capabilities/default.json"), "utf8"));
  assert.ok(cap.windows.includes("main"));
  assert.ok(cap.permissions.includes("core:default"));
  const spawnPerm = cap.permissions.find((p) => typeof p === "object" && p.identifier === "shell:allow-spawn");
  assert.equal(spawnPerm, undefined, "Capabilities must NOT expose shell:allow-spawn to webview");
  const execPerm = cap.permissions.find((p) => typeof p === "object" && p.identifier === "shell:allow-execute");
  assert.equal(execPerm, undefined, "Capabilities must NOT expose shell:allow-execute to webview");

  const cargoToml = fs.readFileSync(path.join(DESKTOP_ROOT, "src-tauri/Cargo.toml"), "utf8");
  assert.ok(cargoToml.includes("tauri-plugin-shell"), "Cargo.toml must include tauri-plugin-shell");

  assert.ok(fs.existsSync(path.join(DESKTOP_ROOT, "dist-tauri/index.html")), "Must have dist-tauri/index.html fallback shell");
  assert.ok(fs.existsSync(path.join(DESKTOP_ROOT, "src-tauri/build.rs")), "Must have src-tauri/build.rs");
  assert.ok(fs.existsSync(path.join(DESKTOP_ROOT, "src-tauri/src/lib.rs")), "Must have src-tauri/src/lib.rs");
  assert.ok(fs.existsSync(path.join(DESKTOP_ROOT, "src-tauri/src/main.rs")), "Must have src-tauri/src/main.rs");
  assert.ok(fs.existsSync(path.join(DESKTOP_ROOT, "src-tauri/icons/icon.ico")), "Must have src-tauri/icons/icon.ico");
  assert.ok(fs.existsSync(path.join(DESKTOP_ROOT, "src-tauri/icons/128x128.png")), "Must have src-tauri/icons/128x128.png");
});
