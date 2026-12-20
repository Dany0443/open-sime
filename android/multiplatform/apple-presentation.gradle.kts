// Temporary adapters while the shipping app still contains both UI and Android services.
// Keep the actual composables in one place. Stop the build if a platform boundary moves.
val screens = rootProject.layout.projectDirectory.dir("../app/src/main/java/md/sime/opensime")
val appleSources = layout.buildDirectory.dir("generated/applePresentation")
val adapted = listOf(
    "core/designsystem/Theme.kt", "core/designsystem/PageEntrance.kt",
    "feature/onboarding/OnboardingScreen.kt", "feature/auth/LoginScreen.kt",
    "feature/settings/SettingsSheet.kt", "feature/subjects/SubjectDetailsSheet.kt",
    "feature/home/HomeScreen.kt", "feature/timetable/TimetableScreen.kt",
)
val unchanged = listOf(
    "feature/auth/SignedOutScreen.kt",
    "core/designsystem/OpenSimeComponents.kt", "navigation/OpenSimeAdaptiveShell.kt",
    "feature/profile/ProfileSheet.kt", "feature/marks/MarksScreen.kt",
    "feature/absences/AbsencesScreen.kt", "feature/homework/HomeworkScreen.kt",
    "feature/home/HomeRefreshBox.kt",
)

tasks.register("prepareApplePresentation") {
    val paths = adapted + unchanged
    inputs.files(paths.map { screens.file(it) })
    outputs.dir(appleSources)
    doLast {
        fun String.replaceSection(from: String, until: String, replacement: String = ""): String {
            val start = indexOf(from)
            val end = if (until.isEmpty()) length else indexOf(until, start + from.length)
            check(start >= 0 && end > start) { "Review platform boundary from $from to $until" }
            return replaceRange(start, end, replacement)
        }

        val out = appleSources.get().asFile
        out.deleteRecursively()
        for (path in paths) {
            val target = out.resolve(path)
            target.parentFile.mkdirs()
            val source = screens.file(path).asFile
            if (path in unchanged) {
                source.copyTo(target)
                continue
            }
            val code = source.readLines().filterNot { line ->
                listOf("android.", "androidx.activity.", "androidx.core.", "androidx.lifecycle.",
                    "androidx.compose.ui.platform.LocalContext", "androidx.compose.ui.platform.LocalView",
                    "java.", "md.sime.opensime.BuildConfig", "md.sime.opensime.core.update.",
                    "md.sime.opensime.core.portal.ChisinauTime", "md.sime.opensime.core.model.TimetableState"
                ).any { line.startsWith("import $it") }
            }.joinToString("\n")
            val result = when (source.name) {
                "Theme.kt" -> code
                    .replaceSection("    companion object {", "/**\n * Extended semantic colors", "}\n\n")
                    .replaceSection("    val view = LocalView.current", "    CompositionLocalProvider(")
                    .replaceSection("private tailrec fun Context.findActivity", "")
                "SettingsSheet.kt" -> code
                    .replaceSection("    checkUpdates:", ") {")
                    .replaceSection("    val context = LocalContext", "    Dialog(")
                    .replaceSection("                    SettingsSection(title = labels", "                    // Section 1:")
                    .replaceSection("    val update = (result", "@Composable\nprivate fun SettingsSection", "}\n\n")
                "LoginScreen.kt", "OnboardingScreen.kt" -> code
                    .replaceSection("    BackHandler(", if (source.name == "LoginScreen.kt") "    fun submit()" else "    // Hero entrance")
                    .replaceSection("    val context = LocalContext.current", "\n}",
                        "    return !reduceMotion && !platform.UIKit.UIAccessibilityIsReduceMotionEnabled()")
                "PageEntrance.kt" -> code
                    .replaceSection("    val context = LocalContext.current", "    val startedAt",
                        "    val systemAnimations = !platform.UIKit.UIAccessibilityIsReduceMotionEnabled()\n")
                    .replace("SystemClock.uptimeMillis()", "(platform.Foundation.NSProcessInfo.processInfo.systemUptime * 1000).toLong()")
                "SubjectDetailsSheet.kt" -> code.replaceSection("    val context = LocalContext.current", "\n}",
                    "    return !platform.UIKit.UIAccessibilityIsReduceMotionEnabled()")
                "HomeScreen.kt" -> code
                    .replaceSection("    val instant = rememberHomeInstant()", "    val lessons = state.today",
                        "    val state = md.sime.opensime.rememberTimetable(snapshot)\n")
                    .replaceSection("    val localTime = instant.", "\n\n", "    val refMinutes = state.minute")
                    .replace("LocalDate.parse(", "md.sime.opensime.core.i18n.parseSchoolDate(")
                    .replace("ChronoUnit.DAYS.between(refDate, dueDate).toInt()", "dueDate.epochDay - refDate.epochDay")
                "TimetableScreen.kt" -> code
                    .replaceSection("/** Update only at a school-day", "@Composable\nfun TimetableScreen")
                    .replace("rememberSchoolDate()", "md.sime.opensime.rememberTimetable(snapshot).date")
                    .replace("LocalDate.parse(", "md.sime.opensime.core.i18n.parseSchoolDate(")
                    .replace("LocalDate.of(2020, 1, 6)", "md.sime.opensime.core.i18n.parseSchoolDate(\"2020-01-06\")")
                    .replace("LocalDate", "md.sime.opensime.core.i18n.SchoolDate")
                    .replace("dayOfWeek.value", "isoWeekday")
                    .replace("ChronoUnit.WEEKS.between(WeekAnchor, timetableWeek(date).first()).toInt()",
                        "((timetableWeek(date).first().epochDay - WeekAnchor.epochDay) / 7)")
                else -> error("Unadapted platform source $path")
            }
            target.writeText(result)
        }
    }
}
