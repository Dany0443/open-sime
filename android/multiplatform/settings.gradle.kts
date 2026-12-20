pluginManagement {
    repositories {
        google {
            content {
                includeGroupByRegex("com\\.android.*")
                includeGroupByRegex("com\\.google.*")
                includeGroupByRegex("androidx.*")
            }
        }
        mavenCentral()
        gradlePluginPortal()
    }
}

dependencyResolutionManagement {
    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
    repositories {
        google()
        mavenCentral()
    }
    versionCatalogs {
        create("libs") {
            from(files("../gradle/libs.versions.toml"))
            // The iOS Compose libraries require Kotlin/Native ABI 2.3.
            version("kotlin", "2.3.21")
        }
    }
}

rootProject.name = "OpenSimeMultiplatform"
include(":app", ":shared")
project(":app").projectDir = file("../app")
