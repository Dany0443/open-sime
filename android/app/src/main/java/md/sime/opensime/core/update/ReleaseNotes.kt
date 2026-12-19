package md.sime.opensime.core.update

private val bullet = Regex("""^([-*+]|\d+\.)\s+""")
private val link = Regex("""\[([^\[\]]+)]\([^)]+\)""")
private val commitHash = Regex("""\([0-9a-f]{7,40}\)$""")
private val maintenance = Regex("""^(chore|ci|build|test|docs)(\([^)]+\))?!?:""")
private val change = Regex("""^(fix|feat|perf|refactor|style|security)(\([^)]+\))?!?:\s*""")

/** One plain-text change per line, for both shared and Android-only GitHub releases. */
internal fun androidReleaseNotes(body: String): String {
    val changes = mutableListOf<StringBuilder>()
    val prose = mutableListOf<CharSequence>()
    var include = true
    for (raw in body.lineSequence()) {
        val line = raw.trim()
        if (line.startsWith('#')) {
            when (line.trimStart('#', ' ').lowercase()) {
                "desktop", "web", "web/desktop", "downloads", "signing status" -> include = false
                "android", "shared", "general" -> include = true
            }
            continue
        }
        if (!include || line.isBlank() || line == "---" || line.startsWith("<!--") ||
            line.startsWith("Open SIME ") || line.startsWith("Built from ") ||
            line.startsWith("Changes since ") || line.startsWith("**Android version:") || line.startsWith("**Android:") ||
            line.contains("Full changelog", ignoreCase = true)) continue

        val text = line.replaceFirst(bullet, "")
        val item = text.replace("**", "").replace("`", "")
            .replace(commitHash, "").trim().replace(link, "$1")
        if (item.isEmpty() || maintenance.containsMatchIn(item)) continue
        when {
            text != line -> changes += StringBuilder(item.replaceFirst(change, "").replaceFirstChar { it.titlecase() })
            raw.first().isWhitespace() && changes.isNotEmpty() -> changes.last().append(' ').append(item)
            else -> prose += item
        }
    }

    // Bound the saved dialog state without cutting through a sentence or a Unicode character.
    return buildString {
        for (item in (if (changes.isEmpty()) prose else changes).take(50)) {
            if (length + item.length + 1 > 8192) break
            if (isNotEmpty()) append('\n')
            append(item)
        }
    }
}
