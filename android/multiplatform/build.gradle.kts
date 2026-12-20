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
    "core/data/AgendaRepository.kt",
    "core/data/SampleAgendaRepository.kt",
    "core/update/ReleaseNotes.kt",
    "feature/subjects/SubjectDetailsData.kt",
).map { "md/sime/opensime/$it" }

val original = layout.projectDirectory.dir("../app/src/main/java")
project(":shared") {
    tasks.register<Sync>("prepareCommonSources") {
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
                exclude("md/sime/opensime/core/model/AgendaModels.kt")
                exclude("md/sime/opensime/core/model/TimetableState.kt")
            }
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
