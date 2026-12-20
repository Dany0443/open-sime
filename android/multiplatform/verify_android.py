"""Compare the shipping and multiplatform debug builds without installing either APK."""

import subprocess
import xml.etree.ElementTree as ET
from pathlib import Path
from zipfile import ZipFile

HERE = Path(__file__).resolve().parent
ANDROID = HERE.parent
APP = Path("app/build")
APK = APP / "outputs/apk/debug/app-debug.apk"


def run_build(directory, *additional_tasks):
    subprocess.run(
        [str(ANDROID / "gradlew"), ":app:testDebugUnitTest", ":app:lintDebug",
         ":app:assembleDebug", ":app:assembleDebugAndroidTest", *additional_tasks],
        cwd=directory, check=True,
    )


def passing_tests(results):
    tests = set()
    for report in results.glob("TEST-*.xml"):
        for case in ET.parse(report).iter("testcase"):
            name = (case.get("classname"), case.get("name"))
            if any(case.find(tag) is not None for tag in ("failure", "error", "skipped")):
                raise SystemExit(f"Test did not pass: {name}")
            tests.add(name)
    if not tests:
        raise SystemExit(f"No test results in {results}")
    return tests


def payload(apk):
    # Code moves between DEX files. Compare the packaged manifest and resources byte for byte.
    with ZipFile(apk) as archive:
        return {name: archive.read(name) for name in archive.namelist()
                if name in ("AndroidManifest.xml", "resources.arsc")
                or name.startswith(("res/", "assets/", "lib/"))}


def main():
    run_build(ANDROID)
    run_build(HERE, ":shared:testAndroidHostTest", ":shared:lint")
    results = APP / "test-results/testDebugUnitTest"
    baseline = passing_tests(ANDROID / results)
    migrated = passing_tests(HERE / results)
    if baseline != migrated:
        raise SystemExit(f"Different test inventories: {baseline ^ migrated}")
    shared = passing_tests(HERE / "shared/build/test-results/testAndroidHostTest")
    if not shared <= baseline:
        raise SystemExit(f"Unexpected host tests: {shared - baseline}")

    original = payload(ANDROID / APK)
    candidate = payload(HERE / APK)
    differences = sorted(name for name in original.keys() | candidate.keys()
                         if original.get(name) != candidate.get(name))
    if differences:
        raise SystemExit(f"Android package differences: {differences}")

    # A successful build can otherwise hide the old source shadowing a shared class.
    shared_output = HERE / "shared/build/classes/kotlin/android/main"
    app_output = HERE / APP / "intermediates/built_in_kotlinc/debug/compileDebugKotlin/classes"
    if not app_output.is_dir():
        raise SystemExit(f"Missing compiled app classes in {app_output}")
    for name in ("core/model/StudentAgendaSnapshot", "feature/subjects/SubjectDetailsData"):
        path = Path("md/sime/opensime") / (name + ".class")
        if not (shared_output / path).is_file() or (app_output / path).exists():
            raise SystemExit(f"Expected only the shared implementation of {name}")
    print(f"{len(baseline)} matching tests, {len(shared)} shared host tests, "
          f"{len(original)} identical Android package entries")


if __name__ == "__main__":
    main()
