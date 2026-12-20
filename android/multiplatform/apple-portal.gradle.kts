import java.util.Base64

// Reuse the verified Android parsing rules and login payload in the iOS client.
// This task never reads application data. Its inputs are the shipping Kotlin sources.
val portalPath = "md/sime/opensime/core/portal"
val portal = rootProject.layout.projectDirectory.dir("../app/src/main/java/$portalPath")
val parsers = listOf(
    "SimePortalModels", "SimeLoginParser", "SimeStudentParser", "SimePortalError", "SimeLogScrubber",
    "SimePortalParser", "SimeGradesParser", "SimeCalendarAndTeachersParser", "SimeAbsencesParser",
    "SimePortalSnapshotMapper",
)
val output = layout.buildDirectory.dir("generated/applePortal")

tasks.register("prepareApplePortal") {
    inputs.files((parsers + "SimePortalSession" + "SimePortalClient").map { portal.file("$it.kt") })
    outputs.dir(output)
    doLast {
        val directory = output.get().dir(portalPath).asFile
        directory.deleteRecursively()
        directory.mkdirs()
        for (name in parsers) {
            val original = portal.file("$name.kt").asFile.readText()
            val source = original.lines().filterNot { it.startsWith("import java.") }.joinToString("\n")
                .replace("org.jsoup", "com.fleeksoft.ksoup")
                .replace("Jsoup", "Ksoup")
                .replace(".allElements", ".getAllElements()")
                .replace(".wholeText", ".getWholeText()")
                .replace("(Locale.ROOT)", "()")
                .replace("String.format(Locale.ROOT, \"\\\\u%04x\", ch.code)", "\"\\\\u\" + ch.code.toString(16).padStart(4, '0')")
                .replace("Normalizer.normalize(replaced, Normalizer.Form.NFD)", "decompose(replaced)")
                .replace("Normalizer.normalize(s, Normalizer.Form.NFD)", "decompose(s)")
                .replace("System.currentTimeMillis()", "kotlin.time.Clock.System.now().toEpochMilliseconds()")
                .replace("java.time.LocalDate.parse(date).dayOfWeek.value", "md.sime.opensime.core.i18n.parseSchoolDate(date).isoWeekday")
                .replace("Instant.ofEpochMilli(", "kotlin.time.Instant.fromEpochMilliseconds(")
                .replace("Base64.getDecoder().decode(", "kotlin.io.encoding.Base64.decode(")
                .replace("String(kotlin.io.encoding.Base64.decode(normalizedB64), StandardCharsets.UTF_8)",
                    "kotlin.io.encoding.Base64.decode(normalizedB64).decodeToString()")
            val result = if (name == "SimeLoginParser") {
                val start = source.indexOf("            val decoder = StandardCharsets.")
                val end = source.indexOf("        } catch", start)
                check(start >= 0 && end > start)
                source.replaceRange(start, end, "            rawBytes.decodeToString(throwOnInvalidSequence = true)\n")
            } else source
            // Keep HTML library types and portal internals out of the Objective-C framework.
            directory.resolve("$name.kt").writeText(result.lines().joinToString("\n") { line ->
                if (listOf("object ", "class ", "data class ", "enum class ", "sealed class ", "open class ")
                    .any { line.startsWith(it) }) "internal $line" else line
            })
        }
        val client = portal.file("SimePortalClient.kt").asFile.readText()
        val ajax = client.substring(client.indexOf("        internal fun buildAjaxPayloadJson("))
            .substringBeforeLast("\n    }")
        directory.resolve("AjaxPayload.kt").writeText("package md.sime.opensime.core.portal\n\n" + ajax.trimIndent())
        val session = portal.file("SimePortalSession.kt").asFile.readText()
        val payload = session.substring(session.indexOf("        internal fun buildLoginPayloadJson("))
            .substringBeforeLast("\n    }")
        directory.resolve("LoginPayload.kt").writeText("package md.sime.opensime.core.portal\n\n" + payload.trimIndent())
    }
}

val fixtures = rootProject.layout.projectDirectory.dir("../app/src/test/resources/fixtures/portal")
val fixtureOutput = layout.buildDirectory.dir("generated/portalTests")
tasks.register("preparePortalFixtures") {
    inputs.dir(fixtures)
    outputs.dir(fixtureOutput)
    doLast {
        val target = fixtureOutput.get().file("$portalPath/SanitizedPortal.kt").asFile
        target.parentFile.mkdirs()
        target.writeText(buildString {
            appendLine("package md.sime.opensime.core.portal")
            appendLine("internal fun fixture(name: String): String = when (name) {")
            for (fixture in fixtures.asFile.listFiles().orEmpty().filter { it.extension in setOf("html", "json") }.sorted()) {
                val bytes = Base64.getEncoder().encodeToString(fixture.readBytes())
                appendLine("    \"${fixture.nameWithoutExtension}\" -> kotlin.io.encoding.Base64.decode(\"$bytes\").decodeToString()")
            }
            appendLine("    else -> error(\"Missing sanitized fixture\")")
            appendLine("}")
        })
    }
}
