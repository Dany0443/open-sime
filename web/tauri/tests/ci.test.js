import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../../../", import.meta.url));
const scripts = path.join(root, ".github", "scripts");
const workflowDir = path.join(root, ".github", "workflows");
const desktopPackages = [
  "linux-x64.AppImage", "linux-arm64.AppImage",
  "windows-x64-setup.exe", "windows-x64.zip",
  "windows-arm64-setup.exe", "windows-arm64.zip",
  "macos-universal.dmg",
].map((suffix) => `Open-SIME-Desktop-${suffix}`);

function repository(t) {
  const cwd = fs.mkdtempSync(path.join(os.tmpdir(), "open-sime-workflow-"));
  t.after(() => fs.rmSync(cwd, { force: true, recursive: true }));
  const git = (...args) =>
    execFileSync("git", args, { cwd, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] }).trim();
  const write = (file, text) => {
    const dest = path.join(cwd, file);
    fs.mkdirSync(path.dirname(dest), { recursive: true });
    fs.writeFileSync(dest, text);
    return dest;
  };
  const commit = (message) => {
    git("-c", "commit.gpgsign=false", "commit", "--quiet", "-m", message);
    return git("rev-parse", "HEAD");
  };
  git("init", "--quiet");
  git("config", "user.email", "test@example.invalid");
  git("config", "user.name", "Workflow Test");
  git("config", "tag.gpgSign", "false");
  return { cwd, git, write, commit };
}

test("CI keeps a required result and publishing permissions stay in the draft jobs", () => {
  const workflows = JSON.parse(execFileSync("python3", ["-c", `
import json, pathlib, sys, yaml
data = {}
for path in pathlib.Path(sys.argv[1]).glob('*.yml'):
    workflow = yaml.safe_load(path.read_text())
    if True in workflow:
        workflow['on'] = workflow.pop(True)
    data[path.name] = workflow
print(json.dumps(data))
`, workflowDir], { encoding: "utf8" }));
  const ci = workflows["ci.yml"];
  assert.ok(ci.on.pull_request);
  assert.equal(ci.on.pull_request.paths, undefined);
  assert.equal(ci.jobs["ci-status"].if, "always()");
  assert.ok(ci.jobs["ci-status"].needs.includes("changes"));
  assert.ok(ci.jobs["ci-status"].needs.includes("android"));
  assert.ok(ci.jobs["ci-status"].needs.includes("desktop"));
  for (const name of ["ci.yml", "desktop.yml", "android-ci.yml", "release.yml", "android-release.yml"]) {
    const workflow = workflows[name];
    assert.equal(workflow.permissions.contents, "read");
    const writable = Object.entries(workflow.jobs)
      .filter(([, job]) => job.permissions?.contents === "write")
      .map(([id]) => id);
    assert.deepEqual(writable, name.endsWith("release.yml") ? ["draft"] : [], name);
  }
  assert.deepEqual(workflows["release.yml"].on.push.tags, ["desktop-v*"]);
  assert.deepEqual(workflows["android-release.yml"].on.push.tags, ["android-v*"]);
  assert.equal(workflows["release.yml"].jobs.build.with.package, true);
  assert.equal(workflows["release.yml"].jobs.build.uses, "./.github/workflows/desktop.yml");
  const desktopBuild = workflows["desktop.yml"].jobs.build;
  assert.deepEqual(Object.fromEntries(desktopBuild.strategy.matrix.include.map(({ platform, target }) => [
    platform, target,
  ])), {
    "linux-x64": "x86_64-unknown-linux-gnu",
    "linux-arm64": "aarch64-unknown-linux-gnu",
    "windows-x64": "x86_64-pc-windows-msvc",
    "windows-arm64": "aarch64-pc-windows-msvc",
    "macos-universal": "aarch64-apple-darwin",
    "macos-x64": "x86_64-apple-darwin",
  });
  const desktopSteps = desktopBuild.steps;
  for (const platform of desktopBuild.strategy.matrix.include.filter(({ platform }) => platform.startsWith("linux-"))) {
    assert.ok(platform.target.startsWith(platform.appimage_arch));
    assert.match(platform.appimagetool_sha256, /^[a-f0-9]{64}$/);
    assert.match(platform.appimage_runtime_sha256, /^[a-f0-9]{64}$/);
  }
  const windowsPackage = desktopSteps.find((step) => step.run?.includes("./tests/windows-package.ps1"));
  const windowsCheck = fs.readFileSync(path.join(root, "desktop", "tests", "windows-package.ps1"), "utf8");
  assert.ok(windowsPackage);
  assert.match(windowsCheck, /Invoke-ExtractedCheck\s+\$program\s+['"]--smoke-test['"]/);
  const mountedMacApp = desktopSteps.find((step) => step.run?.includes("hdiutil attach"));
  assert.match(mountedMacApp.run, /"\$bundle\/Contents\/MacOS\/open-sime-desktop"\s+--smoke-test/);
  assert.match(mountedMacApp.if, /matrix.platform == 'macos-universal'/);
  assert.match(mountedMacApp.run, /lipo -create/);
  assert.match(mountedMacApp.run, /lipo "\$bundle\/Contents\/MacOS\/open-sime-desktop" -verify_arch x86_64 arm64/);
  assert.ok(mountedMacApp["timeout-minutes"] > 0);
  const mobile = workflows["android-release.yml"].jobs;
  assert.deepEqual(mobile.draft.needs, ["build", "ios"]);
  assert.equal(mobile.ios.uses, "./.github/workflows/multiplatform.yml");
  assert.ok(Object.hasOwn(workflows["multiplatform.yml"].on, "workflow_call"));
  assert.equal(mobile.ios.secrets, undefined);
  assert.equal(mobile.ios.needs, "validate");
  assert.equal(mobile.build.needs, "validate");
  const ipa = workflows["multiplatform.yml"].jobs.ios.steps.find(step => step.with?.path?.endsWith(".ipa"));
  assert.ok(ipa);
  assert.ok(mobile.draft.steps.some(step => step.uses?.startsWith("actions/download-artifact@") &&
    step.with.name === ipa.with.name));
  assert.ok(mobile.build.steps.some((step) =>
    step.run?.includes("assembleRelease bundleRelease")));
});

test("desktop drafts require both Linux and Windows architectures and a single universal DMG", (t) => {
  const { cwd, git, write, commit } = repository(t);
  write("desktop/Cargo.toml", '[package]\nversion = "2.0.0"\n');
  git("add", "desktop");
  const sha = commit("test: add Desktop release version");
  git("update-ref", "refs/remotes/origin/main", sha);
  git("tag", "desktop-v2.0.0");
  const cli = write("bin/gh", `#!/usr/bin/env bash
case "$1 $2" in
  'api repos/owner/repo/commits/desktop-v2.0.0') printf '%s\\n' "${sha}" ;;
  'release view') [[ "$5" == url ]] && printf '%s\\n' 'https://example.invalid/draft' ;;
  'release create') printf '%s\\n' "$@" > "$TEST_UPLOAD" ;;
  *) exit 99 ;;
esac
`);
  fs.chmodSync(cli, 0o755);
  const upload = path.join(cwd, "upload");
  const run = () => spawnSync("bash", [
    path.join(scripts, "release.sh"), "draft", "desktop", "assets",
  ], {
    cwd, encoding: "utf8",
    env: {
      ...process.env,
      PATH: `${path.dirname(cli)}${path.delimiter}${process.env.PATH}`,
      GITHUB_REPOSITORY: "owner/repo",
      GITHUB_REF: "refs/tags/desktop-v2.0.0",
      GITHUB_REF_NAME: "desktop-v2.0.0",
      GITHUB_STEP_SUMMARY: path.join(cwd, "summary"),
      TEST_UPLOAD: upload,
    },
  });
  for (const name of desktopPackages) write(`assets/${name}`, "synthetic package");
  const missing = "Open-SIME-Desktop-windows-arm64-setup.exe";
  fs.unlinkSync(path.join(cwd, "assets", missing));
  assert.ok(run().stderr.includes(missing));
  assert.equal(fs.existsSync(upload), false);
  write(`assets/${missing}`, "synthetic package");
  const complete = run();
  assert.equal(complete.status, 0, complete.stderr);
  const uploaded = fs.readFileSync(upload, "utf8").split("\n").filter((arg) => arg.startsWith("assets/"));
  assert.deepEqual(uploaded.sort(), [...desktopPackages, "checksums-desktop.txt"].map((name) => `assets/${name}`).sort());
  const checksums = fs.readFileSync(path.join(cwd, "assets/checksums-desktop.txt"), "utf8");
  assert.deepEqual(checksums.trim().split("\n").map((line) => line.split("  ")[1]).sort(), [...desktopPackages].sort());
});

test("CI routes platform edits and shared inputs to the correct jobs", (t) => {
  const { cwd, git, write, commit } = repository(t);
  write("README.md", "starting point");
  git("add", ".");
  let base = commit("chore: create test repository");
  const routed = (ref) => execFileSync("bash", [path.join(scripts, "ci-paths.sh"), ref], {
    cwd, encoding: "utf8",
  }).trim().split("\n").filter((line) => line.endsWith("=true")).map((line) => line.split("=")[0]);

  for (const [file, expected] of [
    ["desktop/src/main.rs", ["desktop"]],
    ["android/app/build.gradle.kts", ["android"]],
    ["android/app/src/test/resources/fixtures/portal/shared.html", ["desktop", "android"]],
    ["web/server.js", ["web", "wrapper_tools"]],
    ["web/tauri/src-tauri/icons/icon.icns", ["wrapper_tools", "wrapper"]],
    ["desktop/assets/icon.icns", ["desktop"]],
    [".github/workflows/release.yml", ["wrapper_tools", "desktop"]],
    [".github/workflows/android-release.yml", ["wrapper_tools", "android"]],
    [".github/scripts/release.sh", ["wrapper_tools", "desktop", "android"]],
    ["docs/releasing.md", []],
  ]) {
    write(file, "fixture");
    git("add", file);
    const head = commit(`test: change ${file}`);
    assert.deepEqual(routed(base), expected, file);
    base = head;
  }
  assert.deepEqual(routed("missing-ref"), ["web", "wrapper_tools", "wrapper", "desktop", "android"]);
});

test("release validation accepts Android versions without a manual code and rejects downgrades", (t) => {
  const { cwd, git, write, commit } = repository(t);
  write("desktop/Cargo.toml", '[package]\nversion = "2.0.0"\n');
  write("android/app/build.gradle.kts", '    versionName = "2.0.0"\n    versionCode = 3\n');
  git("add", ".");
  const first = commit("test: add version fixtures");
  git("update-ref", "refs/remotes/origin/main", first);
  git("tag", "desktop-v2.0.0", first);
  git("tag", "desktop-v2.0.1", first);
  git("tag", "android-v2.0.0", first);

  const run = (track, tag) => spawnSync("bash", [path.join(scripts, "release.sh"), "validate", track], {
    cwd, encoding: "utf8",
    env: { ...process.env, GITHUB_REF: `refs/tags/${tag}`, GITHUB_REF_NAME: tag, GITHUB_OUTPUT: path.join(cwd, "outputs") },
  });
  assert.equal(run("desktop", "desktop-v2.0.0").status, 0);
  assert.match(run("desktop", "android-v2.0.0").stderr, /Select an existing desktop-v/);
  assert.match(run("desktop", "desktop-v2.0.1").stderr, /expects version 2\.0\.1/);
  assert.equal(run("android", "android-v2.0.0").status, 0);

  write("android/app/build.gradle.kts", '    versionName = "2.0.1"\n');
  git("add", "android");
  const second = commit("test: bump the Android release version");
  git("tag", "android-v2.0.1", second);
  assert.match(run("android", "android-v2.0.1").stderr, /must point to a commit on main/);
  git("update-ref", "refs/remotes/origin/main", second);
  assert.equal(run("android", "android-v2.0.1").status, 0);
  assert.match(run("android", "android-v2.0.0").stderr, /checked-out commit does not match/);
  write("android/app/build.gradle.kts", '    versionName = "1.9.0"\n');
  git("add", "android");
  const third = commit("test: try to release an older Android version");
  git("update-ref", "refs/remotes/origin/main", third);
  git("tag", "android-v1.9.0", third);
  assert.match(run("android", "android-v1.9.0").stderr, /must be greater than android-v2.0.1/);
});

test("draft preparation checks provenance, protects published releases, and attaches only track assets", (t) => {
  const { cwd, git, write, commit } = repository(t);
  write("android/app/build.gradle.kts", '    versionName = "2.0.0"\n    versionCode = 3\n');
  git("add", "android");
  const sha = commit("test: add Android release version");
  git("update-ref", "refs/remotes/origin/main", sha);
  git("tag", "android-v2.0.0");
  write("assets/Open-Sime-Android-v2.0.0.apk", "test APK");
  write("assets/Open-SIME-v2.0.0.aab", "test AAB");
  write("assets/unrelated.zip", "should never be uploaded");
  const cli = write("bin/gh", `#!/usr/bin/env bash
case "$1 $2" in
  'api repos/owner/repo/commits/android-v2.0.0') printf '%s\\n' "$TEST_REMOTE_SHA" ;;
  'release view')
    if [[ "$4" == --json && "$5" == isDraft,body ]]; then
      [[ -n "${"${TEST_DRAFT:-}"}" ]] || exit 1
      printf '%s\\n' "$TEST_DRAFT"
    else
      printf '%s\\n' 'https://example.invalid/draft'
    fi ;;
  'release create'|'release upload') printf '%s\\n' "$*" >> "$TEST_WRITES" ;;
  *) exit 99 ;;
esac
`);
  fs.chmodSync(cli, 0o755);

  const writes = path.join(cwd, "writes");
  const run = (draft, remote = sha) => spawnSync("bash", [
    path.join(scripts, "release.sh"), "draft", "android", "assets",
  ], {
    cwd, encoding: "utf8",
    env: {
      ...process.env,
      PATH: `${path.dirname(cli)}${path.delimiter}${process.env.PATH}`,
      GITHUB_REPOSITORY: "owner/repo",
      GITHUB_REF: "refs/tags/android-v2.0.0",
      GITHUB_REF_NAME: "android-v2.0.0",
      GITHUB_STEP_SUMMARY: path.join(cwd, "summary"),
      TEST_DRAFT: JSON.stringify(draft) ?? "",
      TEST_REMOTE_SHA: remote,
      TEST_WRITES: writes,
    },
  });

  assert.match(run(undefined, "another-commit").stderr, /no longer points/);
  const ipa = "Open-SIME-iOS-v2.0.0-unsigned.ipa";
  assert.ok(run(undefined).stderr.includes(ipa));
  const packageIpa = (version) => execFileSync("python3", ["-c", `
import plistlib, sys, zipfile
with zipfile.ZipFile(sys.argv[1], 'w') as archive:
    archive.writestr('Payload/OpenSime.app/Info.plist', plistlib.dumps({
        'CFBundleShortVersionString': sys.argv[2],
        'CFBundleIdentifier': 'md.sime.opensime.preview',
    }))
    archive.writestr('Payload/OpenSime.app/OpenSime', b'test executable')
`, path.join(cwd, "assets", ipa), version]);
  packageIpa("1.9.0");
  assert.match(run(undefined).stderr, /IPA version/);
  packageIpa("2.0.0");
  assert.match(run({ isDraft: false }).stderr, /already published/);
  assert.match(run({ isDraft: true, body: "<!-- open-sime-source: another-commit -->" }).stderr, /cannot be verified/);
  assert.equal(fs.existsSync(writes), false);
  assert.equal(run(undefined).status, 0);
  const create = fs.readFileSync(writes, "utf8");
  assert.match(create, /release create android-v2\.0\.0/);
  assert.match(create, /--verify-tag.*--draft --latest=false/);
  assert.match(create, /assets\/checksums-android\.txt/);
  assert.ok(create.includes(`assets/${ipa}`));
  assert.ok(fs.readFileSync(path.join(cwd, "assets/checksums-android.txt"), "utf8").includes(ipa));
  assert.doesNotMatch(create, /unrelated\.zip/);

  const retry = run({ isDraft: true, body: `Notes\n\n<!-- open-sime-source: ${sha} -->\n` });
  assert.equal(retry.status, 0, retry.stderr);
  assert.match(fs.readFileSync(writes, "utf8"), /release upload android-v2\.0\.0 --clobber/);
});
