plugins {
    kotlin("multiplatform")
    alias(libs.plugins.kotlin.compose)
    id("com.android.kotlin.multiplatform.library")
    id("com.android.lint")
}

apply(from = "../apple-presentation.gradle.kts")
apply(from = "../apple-portal.gradle.kts")

val ksoup = "com.fleeksoft.ksoup:ksoup:0.2.6"

// AGP lint reads generated sources independently of Kotlin compilation.
tasks.matching { it.name == "preAndroidMainBuild" }.configureEach {
    dependsOn("prepareAndroidPresentation", "prepareCommonSources")
}

tasks.matching { it.name == "preAndroidHostTestBuild" }.configureEach {
    dependsOn("prepareApplePortal", "preparePortalFixtures")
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
            dependencies {
                implementation("org.jetbrains.compose.ui:ui:1.12.2")
                implementation("org.jetbrains.compose.material3:material3:1.12.0-alpha03")
            }
        }
        androidMain {
            kotlin.srcDir(tasks.named("prepareAndroidPresentation"))
            dependencies {
                implementation(project.dependencies.platform(libs.androidx.compose.bom))
                implementation(libs.androidx.compose.ui)
                implementation(libs.androidx.compose.ui.graphics)
                implementation(libs.androidx.compose.material3)
                implementation(libs.androidx.core.ktx)
                implementation(libs.androidx.lifecycle.runtime.compose)
                implementation(libs.androidx.activity.compose)
            }
        }
        iosMain {
            kotlin.srcDir(tasks.named("prepareApplePresentation"))
            kotlin.srcDir(tasks.named("prepareApplePortal"))
            dependencies { implementation(ksoup) }
        }
        iosTest {
            kotlin.srcDir(tasks.named("preparePortalFixtures"))
        }
        getByName("androidHostTest") {
            // Exercise the Swift-facing Kotlin presentation on hosts without Xcode.
            kotlin.srcDir("src/iosMain/kotlin")
            kotlin.srcDir("src/iosTest/kotlin")
            kotlin.exclude("**/ChisinauTime.ios.kt")
            kotlin.srcDir(tasks.named("prepareApplePortal"))
            kotlin.srcDir(tasks.named("preparePortalFixtures"))
            dependencies {
                implementation(libs.junit)
                implementation(ksoup)
            }
            kotlin.srcDir("../../app/src/test/java/md/sime/opensime")
            kotlin.include(
                "md/sime/opensime/core/portal/*.kt",
                "md/sime/opensime/core/i18n/PortalErrors.kt",
                "md/sime/opensime/PreviewAgenda.kt",
                "md/sime/opensime/PreviewTest.kt",
                "md/sime/opensime/PreviewTestCase.kt",
                "NavigationAndLocalizationTest.kt",
                "core/model/AcademicAveragesTest.kt",
                "core/model/TimetableStateTest.kt",
                "feature/subjects/SubjectDetailsTest.kt",
            )
        }
    }
}
