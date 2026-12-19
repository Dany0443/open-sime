package md.sime.opensime

import androidx.test.ext.junit.runners.AndroidJUnit4
import md.sime.opensime.core.update.GitHubUpdateChecker
import md.sime.opensime.core.update.UpdateResult
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class GitHubUpdateCheckerTest {
    private fun release(asset: String, url: String = "https://github.com/Dany0443/open-sime/releases/tag/v1", draft: Boolean = false, prerelease: Boolean = false) =
        """{"tag_name":"v1","html_url":"$url","draft":$draft,"prerelease":$prerelease,"body":"Notes","assets":[{"name":"$asset"}]}"""
    private fun check(body: String) = GitHubUpdateChecker.parse(body, "1.3.0")
    @Test fun excludesMissingOrUnrelatedAssets() {
        assertEquals(UpdateResult.NoUpdate, check("[]"))
        listOf("desktop.exe", "Open-Sime-Android-v1.3.apk.bad", "Open-Sime-Android-v1.bad.apk", "Open-Sime-Android-v1.3.1-debug.apk").forEach {
            assertEquals(UpdateResult.NoUpdate, check("[${release(it)}]"))
        }
    }
    @Test fun distinguishesCurrentAndroidVersionFromMissingAndroidAssets() {
        listOf("Open-Sime-Android-v1.3.0.apk", "Open-Sime-Android-v1.2.9.apk").forEach {
            assertEquals(UpdateResult.UpToDate, check("[${release(it)}]"))
        }
        assertEquals(UpdateResult.NoUpdate, check("[${release("desktop.exe")}]"))
    }
    @Test fun validatesReleaseAndSelectsNewestAndroidCode() {
        val newer = release("Open-Sime-Android-v1.10.0.apk")
        val older = release("Open-Sime-Android-v1.9.0.apk")
        val result = check("[$older,$newer]") as UpdateResult.Available
        assertEquals("1.10.0", result.update.version)
        assertEquals("https://github.com/Dany0443/open-sime/releases/tag/v1", result.update.releaseUrl)
        assertEquals(UpdateResult.NoUpdate, check("[${release("Open-Sime-Android-v1.10.0.apk", url = "https://evil.example/release")}]") )
        assertEquals(UpdateResult.NoUpdate, check("[${release("Open-Sime-Android-v1.10.0.apk", url = "https://github.com/other/repo/releases/tag/v1")}]") )
        assertEquals(UpdateResult.NoUpdate, check("[${release("Open-Sime-Android-v1.10.0.apk", draft = true)}]"))
        assertEquals(UpdateResult.NoUpdate, check("[${release("Open-Sime-Android-v1.10.0.apk", prerelease = true)}]"))
    }

    private fun notes(body: String): String {
        val release = org.json.JSONObject(release("Open-Sime-Android-v1.4.3.apk")).put("body", body)
        return (check("[$release]") as UpdateResult.Available).update.notes
    }

    @Test fun sharedReleasesOnlyShowAndroidChangesEvenAfterLongSections() {
        val body = """
            # Open SIME v1.3.0
            Changes since v1.1.0.
            ### Desktop
            - ${"Other platform. ".repeat(50)}
            ### Android
            - **Open subjects directly.** Tap a grade. (`ba6bf65`)
            - Improved [settings](https://example.invalid)
            ### Web
            - Server changes
        """.trimIndent()
        assertEquals("Open subjects directly. Tap a grade.\nImproved settings", notes(body))
    }

    @Test fun androidReleaseShowsCompleteChangesWithoutBuildMetadata() {
        val body = """
            Open SIME Android 1.4.3
            Built from `57dab5234820ad1adf49223ea525ebfb74d8df18`.
            <!-- open-sime-source: 57dab5234820ad1adf49223ea525ebfb74d8df18 -->
            ### Changes since android-v1.4.2
            - chore(android): bump version to 1.4.3 (57dab52)
            - fix(grades): correct the semester average (0ca62a6)
            - feat(android): show the full timetable (13c5929)
        """.trimIndent()
        assertEquals("Correct the semester average\nShow the full timetable", notes(body))
        assertEquals("", notes("### Desktop\n- A new installer"))
        assertEquals("Plain notes", notes("Plain notes"))
    }

    @Test fun curatedNotesKeepWrappedItemsAndOmitReleaseFooters() {
        val body = """
            ## Open SIME Android v1.4.0
            ### What’s new
            - **Open subjects directly.** Tap a grade
              to see the details.
            ### Improvements and fixes
            - Check for updates.
            **Android version:** `1.4.0` · **versionCode:** `6`
            [Full changelog](https://example.invalid)
        """.trimIndent()
        assertEquals("Open subjects directly. Tap a grade to see the details.\nCheck for updates.", notes(body))
    }

    @Test fun malformedJsonIsUnavailable() {
        assertEquals(UpdateResult.Unavailable, check("not json"))
    }
}
