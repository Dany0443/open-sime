import com.android.build.api.dsl.ApplicationExtension
import org.jetbrains.kotlin.gradle.tasks.KotlinCompile

plugins {
    alias(libs.plugins.android.application) apply false
    alias(libs.plugins.kotlin.compose) apply false
    id("com.android.kotlin.multiplatform.library") version libs.versions.agp.get() apply false
    kotlin("multiplatform") version libs.versions.kotlin.get() apply false
}

// These Kotlin files already compile unchanged across platforms. Keep one source of truth.
val portable = listOf(
    "core/designsystem/OpenSimeIcons.kt",
    "navigation/TopLevelDestination.kt",
    "core/data/AgendaRepository.kt",
    "core/data/SampleAgendaRepository.kt",
    "core/update/ReleaseNotes.kt",
    "feature/subjects/SubjectDetailsData.kt",
).map { "md/sime/opensime/$it" }

// Compile the current Compose screens in androidMain with the same AndroidX versions.
val presentation = listOf(
    "core/designsystem/**",
    "core/portal/ChisinauTime.kt",
    "navigation/**",
    "feature/absences/**",
    "feature/home/**",
    "feature/homework/**",
    "feature/marks/**",
    "feature/onboarding/**",
    "feature/profile/**",
    "feature/subjects/SubjectDetailsSheet.kt",
    "feature/timetable/**",
).map { "md/sime/opensime/$it" }

val original = layout.projectDirectory.dir("../app/src/main/java")
val stringsPath = "md/sime/opensime/core/i18n/AppStrings.kt"
val catalogs = layout.buildDirectory.dir("generated/catalogs")

// Keep one translation source. Only the Android host knows about portal exceptions.
val splitStrings = tasks.register("splitStrings") {
    val source = original.file(stringsPath)
    inputs.file(source)
    outputs.dir(catalogs)
    doLast {
        catalogs.get().asFile.deleteRecursively()
        val text = source.asFile.readText()
        fun section(start: String, end: String): String {
            val from = text.indexOf(start)
            val to = text.indexOf(end, from)
            check(from >= 0 && to > from) { "Check AppStrings.kt boundaries: $start to $end" }
            return text.substring(from, to)
        }
        fun write(path: String, content: String) {
            val file = catalogs.get().file(path).asFile
            file.parentFile.mkdirs()
            file.writeText(content)
        }
        val imports = section("package md.sime.opensime.core.i18n", "/**")
        val errorFunction = "fun AppStrings.errorMessageFor("
        val errors = text.indexOf(errorFunction)
        check(errors >= 0) { "Missing Android error mapper in AppStrings.kt" }
        val (errorImports, uiImports) = imports.lines().partition {
            it.startsWith("import md.sime.opensime.core.portal.") || it.endsWith(".StudentMismatchException")
        }
        val packageLine = text.substringBefore("\n")
        write("app/$stringsPath", packageLine + "\n" + errorImports.joinToString("\n") + "\n" + text.substring(errors))
        val declarations = section("enum class AppLanguage", errorFunction).trimEnd()
        val body = if (declarations.endsWith("*/")) declarations.substringBeforeLast("/**") else declarations
        val average = section("        val locale = Locale.forLanguageTag", "    }\n")
        val model = "md.sime.opensime.core.model"
        write("common/SharedStrings.kt", uiImports.filterNot { it.startsWith("import java.") }.joinToString("\n") +
            body.replace(average, "        return $model.formatAverage(value, $model.gradeLocale(language.localeTag))\n")
                .replace("LocalDate.parse(", "parseSchoolDate(")
                .replace("date.dayOfWeek.value", "date.isoWeekday")
                .replace("ChronoUnit.DAYS.between(ref, target).toInt()", "target.epochDay - ref.epochDay"))
    }
}

project(":shared") {
    tasks.register<Sync>("prepareAndroidPresentation") {
        from(original) {
            include(presentation)
            exclude(portable)
        }
        into(layout.buildDirectory.dir("generated/androidPresentation"))
    }
    tasks.register<Sync>("prepareCommonSources") {
        dependsOn(splitStrings)
        from(catalogs.map { it.dir("common") })
        from(original) { include(portable) }
        into(layout.buildDirectory.dir("generated/commonSources"))
    }
}

// Keep the shipping app, manifest, resources, build types and tests intact.
project(":app") {
    layout.buildDirectory.set(rootProject.layout.projectDirectory.dir("app/build"))
    pluginManager.withPlugin("com.android.application") {
        dependencies.add("implementation", project(":shared"))
        // Preserve module-internal access and smart casts across the migration boundary.
        val sharedBuild = project(":shared").layout.buildDirectory.get().asFile
        tasks.withType<KotlinCompile>().configureEach {
            friendPaths.from(libraries.filter { it.startsWith(sharedBuild) })
        }
        val androidDir = layout.buildDirectory.dir("generated/androidSources")
        val androidSources = tasks.register<Sync>("prepareAndroidSources") {
            from(original) {
                exclude(portable)
                exclude(presentation)
                exclude(stringsPath)
                exclude("md/sime/opensime/core/model/AgendaModels.kt")
                exclude("md/sime/opensime/core/model/TimetableState.kt")
            }
            dependsOn(splitStrings)
            from(catalogs.map { it.dir("app") })
            into(androidDir)
        }
        tasks.named("preBuild") { dependsOn(androidSources) }
        extensions.configure<ApplicationExtension> {
            sourceSets.getByName("main").apply {
                java.directories.clear()
                kotlin.directories.clear()
                kotlin.directories.add(androidDir.get().asFile.absolutePath)
            }
        }
    }
}
