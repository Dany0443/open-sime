package md.sime.opensime.core.portal

internal object SimeUrlValidator {
    const val HOST: String = "agenda.sime.md"
    const val BASE_URL: String = "https://$HOST"
    const val PUBLIC_PORTAL_URL: String = "$BASE_URL/ords/r/agenda/main/public"

    const val FLOW_ID: String = "104"
    const val FLOW_STEP_ID: String = "1"
    const val ITEM_STUDENT_ID: String = "P1_ELEVE_ID"
    const val ITEM_LAST_EVALS: String = "P1_LAST_3_EVAL_LIST"
    const val ITEM_HOMEWORK: String = "P1_HOMEWORK"

    private val JS_ESCAPE_RE = Regex("""\\u([0-9a-fA-F]{4})|\\x([0-9a-fA-F]{2})|\\([\s\S])""")

    fun resolveSimeUrl(target: String, base: String = "$BASE_URL/"): String {
        val raw = target.trim()
        if (base !in setOf("$BASE_URL/", "$BASE_URL/ords/") || raw.isEmpty() ||
            raw.startsWith("//") || raw.any { it.isWhitespace() || it.isISOControl() || it == '\\' }) {
            throw SimeNetworkError("Invalid portal address")
        }
        val url = when {
            raw.startsWith("$BASE_URL/") -> raw
            raw.startsWith("/") -> BASE_URL + raw
            ':' in raw.substringBefore('/').substringBefore('?') -> throw SimeNetworkError("Invalid portal origin")
            else -> base + raw
        }
        if (!url.startsWith("$BASE_URL/ords/") || url.substringBefore('?').split('/').any { it == ".." || it == "." }) {
            throw SimeNetworkError("Invalid portal path")
        }
        return url
    }

    fun unescapeJs(value: String): String =
        JS_ESCAPE_RE.replace(value) { match ->
            val uHex = match.groupValues[1]
            val xHex = match.groupValues[2]
            val charEsc = match.groupValues[3]
            when {
                uHex.isNotEmpty() -> uHex.toInt(16).toChar().toString()
                xHex.isNotEmpty() -> xHex.toInt(16).toChar().toString()
                else -> charEsc
            }
        }

    fun safeUnquote(value: String): String = runCatching {
        val input = value.encodeToByteArray()
        val bytes = ByteArray(input.size)
        var read = 0
        var written = 0
        while (read < input.size) {
            val current = input[read++]
            bytes[written++] = if (current.toInt() == '%'.code) {
                val hex = input.decodeToString(read, read + 2)
                read += 2
                hex.toInt(16).toByte()
            } else current
        }
        bytes.decodeToString(0, written, throwOnInvalidSequence = true)
    }.getOrDefault(value)

    fun encodeUriComponent(value: String) = buildString {
        for (byte in value.encodeToByteArray()) {
            val number = byte.toInt() and 255
            val char = number.toChar()
            if (char in 'a'..'z' || char in 'A'..'Z' || char in '0'..'9' || char in "-._~") append(char)
            else append('%').append(number.toString(16).uppercase().padStart(2, '0'))
        }
    }
}
