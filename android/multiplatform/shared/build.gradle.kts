plugins {
    kotlin("multiplatform")
    id("com.android.kotlin.multiplatform.library")
}

kotlin {
    android {
        namespace = "md.sime.opensime.shared"
        compileSdk = 37
        minSdk = 26
        withHostTestBuilder {}.configure {}
        compilerOptions { jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_21) }
    }

    sourceSets {
        commonMain {
            kotlin.srcDir(tasks.named("prepareCommonSources"))
        }
        getByName("androidHostTest") {
            dependencies { implementation(libs.junit) }
            kotlin.srcDir("../../app/src/test/java")
            kotlin.include(
                "md/sime/opensime/core/model/AcademicAveragesTest.kt",
                "md/sime/opensime/feature/subjects/SubjectDetailsTest.kt",
            )
        }
    }
}
