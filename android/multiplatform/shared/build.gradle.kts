plugins {
    kotlin("multiplatform")
    id("com.android.kotlin.multiplatform.library")
}

// Reuse the language definitions, string data, labels and plural forms. The Android
// composition local, java.time formatters and portal exception mapping stay in :app.
val preparePreviewCatalog by tasks.registering {
    val path = "md/sime/opensime/core/i18n/AppStrings.kt"
    val source = layout.projectDirectory.file("../../app/src/main/java/$path")
    val output = layout.buildDirectory.dir("generated/previewCatalog")
    inputs.file(source)
    outputs.dir(output)
    doLast {
        val text = source.asFile.readText()
        fun section(start: String, end: String): String {
            val from = text.indexOf(start)
            val to = text.indexOf(end, from)
            check(from >= 0 && to > from) { "Check AppStrings.kt boundaries: $start to $end" }
            return text.substring(from, to)
        }
        val file = output.get().file(path).asFile
        file.parentFile.mkdirs()
        file.writeText(buildString {
            appendLine("package md.sime.opensime.core.i18n")
            appendLine("import md.sime.opensime.core.model.*")
            appendLine("import kotlin.math.abs")
            append("internal " + section("enum class AppLanguage", "@Immutable"))
            append("internal " + section("data class AppStrings(", "    fun formatAverage("))
            append(section("    fun formatMinutes(", "object AppStringCatalog"))
            append("internal " + section("object AppStringCatalog", "val LocalAppStrings"))
        })
    }
}

// AGP lint reads generated sources independently of Kotlin compilation.
tasks.matching { it.name == "preAndroidHostTestBuild" }.configureEach {
    dependsOn(preparePreviewCatalog)
}

kotlin {
    android {
        namespace = "md.sime.opensime.shared"
        compileSdk = 37
        minSdk = 26
        withHostTestBuilder {}.configure {}
        compilerOptions { jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_21) }
    }

    listOf(iosArm64(), iosSimulatorArm64()).forEach { target ->
        target.binaries.framework {
            baseName = "OpenSimeShared"
            isStatic = true
        }
    }

    sourceSets {
        commonMain {
            kotlin.srcDir(tasks.named("prepareCommonSources"))
        }
        iosMain {
            kotlin.srcDir(preparePreviewCatalog)
        }
        getByName("androidHostTest") {
            // Exercise the Swift-facing Kotlin presentation on hosts without Xcode.
            kotlin.srcDir(preparePreviewCatalog)
            kotlin.srcDir("src/iosMain/kotlin")
            kotlin.srcDir("src/iosTest/kotlin")
            dependencies { implementation(libs.junit) }
            kotlin.srcDir("../../app/src/test/java")
            kotlin.include(
                "md/sime/opensime/PreviewAgenda.kt",
                "md/sime/opensime/PreviewTest.kt",
                "md/sime/opensime/PreviewTestCase.kt",
                "md/sime/opensime/core/i18n/AppStrings.kt",
                "md/sime/opensime/core/model/AcademicAveragesTest.kt",
                "md/sime/opensime/core/model/TimetableStateTest.kt",
                "md/sime/opensime/feature/subjects/SubjectDetailsTest.kt",
            )
        }
    }
}
