"""Compare the shipping and multiplatform debug builds without installing either APK."""

import os
import re
from collections import Counter
import subprocess
import xml.etree.ElementTree as ET
from pathlib import Path
from zipfile import ZipFile

HERE = Path(__file__).resolve().parent
ANDROID = HERE.parent
WRAPPER = ANDROID / ("gradlew.bat" if os.name == "nt" else "gradlew")
APP = Path("app/build")
APK = APP / "outputs/apk/debug/app-debug.apk"


def run_build(directory, *additional_tasks):
    subprocess.run(
        [str(WRAPPER), ":app:testDebugUnitTest", ":app:lintDebug",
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


def compiled_classes(directory):
    root = directory / "md/sime/opensime"
    classes = {path.relative_to(root).as_posix() for path in root.rglob("*.class")}
    if not classes:
        raise SystemExit(f"No compiled Open SIME classes in {root}")
    return classes


def class_inventory(names):
    # Kotlin 2.3 renumbered nested lambdas from $lambda$7$lambda$6 to $lambda$4$0.
    # Keep the enclosing method, nesting depth, inline operation and class count.
    def normalize(match):
        return "$lambda" * len(re.findall(r"\$\d+", match.group()))

    return Counter(re.sub(r"\$lambda\$\d+(?:\$(?:lambda\$)?\d+)*(?=\$\$inlined\$)", normalize, name)
                   for name in names)


def main():
    run_build(ANDROID)
    run_build(HERE, ":shared:testAndroidHostTest", ":shared:lint")
    results = APP / "test-results/testDebugUnitTest"
    baseline = passing_tests(ANDROID / results)
    migrated = passing_tests(HERE / results)
    if baseline != migrated:
        raise SystemExit(f"Different test inventories: {baseline ^ migrated}")
    shared = passing_tests(HERE / "shared/build/test-results/testAndroidHostTest")
    preview = {case for case in shared if case[0] == "md.sime.opensime.PreviewTest"}
    if not preview:
        raise SystemExit("No iOS presentation tests ran on the host")
    portal = {case for case in shared if case[0] == "md.sime.opensime.core.portal.PortalFixtureTest"}
    if not portal:
        raise SystemExit("No iOS portal fixture tests ran on the host")
    suites = {
        "md.sime.opensime.NavigationAndLocalizationTest",
        "md.sime.opensime.core.model.AcademicAveragesTest",
        "md.sime.opensime.core.model.TimetableStateTest",
        "md.sime.opensime.feature.subjects.SubjectDetailsTest",
    }
    expected_tests = {case for case in baseline if case[0] in suites} | preview | portal
    if shared != expected_tests:
        raise SystemExit(f"Different shared test inventories: {shared ^ expected_tests}")

    original = payload(ANDROID / APK)
    candidate = payload(HERE / APK)
    differences = sorted(name for name in original.keys() | candidate.keys()
                         if original.get(name) != candidate.get(name))
    if differences:
        raise SystemExit(f"Android package differences: {differences}")

    # A successful build can otherwise hide the old source shadowing a shared class.
    output = APP / "intermediates/built_in_kotlinc/debug/compileDebugKotlin/classes"
    shipping = compiled_classes(ANDROID / output)
    host = compiled_classes(HERE / output)
    library = compiled_classes(HERE / "shared/build/classes/kotlin/android/main")
    if duplicates := host & library:
        raise SystemExit(f"Duplicate shared classes: {sorted(duplicates)}")
    # Kotlin names the generated comparator after the function containing sortedBy.
    moved = {
        "core/model/TimetableState$Companion$derive$day$$inlined$sortedBy$1.class":
            "core/model/SchoolDayKt$lessonsOn$$inlined$sortedBy$1.class",
    }
    expected = {moved.get(name, name) for name in shipping}
    if missing := class_inventory(expected) - class_inventory(host | library):
        raise SystemExit(f"Missing Android classes: {sorted(missing.elements())}")
    migrated_classes = {
        "core/model/StudentAgendaSnapshot.class",
        "feature/home/HomeScreenKt.class",
        "feature/marks/MarksScreenKt.class",
        "feature/timetable/TimetableScreenKt.class",
        "feature/absences/AbsencesScreenKt.class",
        "feature/homework/HomeworkScreenKt.class",
    }
    if outside := migrated_classes - library:
        raise SystemExit(f"Expected in the multiplatform module: {sorted(outside)}")
    print(f"{len(baseline)} matching tests, {len(shared)} shared host tests ({len(preview)} preview, {len(portal)} portal), "
          f"{len(shipping)} original classes accounted for, "
          f"{len(original)} identical Android package entries")


if __name__ == "__main__":
    main()
