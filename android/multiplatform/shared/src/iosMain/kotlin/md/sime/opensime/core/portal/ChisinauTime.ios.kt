package md.sime.opensime.core.portal

import md.sime.opensime.core.i18n.parseSchoolDate
import platform.Foundation.*
import kotlin.time.Clock
import kotlin.time.Instant

@Suppress("CAST_NEVER_SUCCEEDS")
internal fun decompose(value: String): String =
    (value as NSString).decomposedStringWithCanonicalMapping

internal object ChisinauTime {
    private fun formatter(pattern: String) = NSDateFormatter().apply {
        locale = NSLocale(localeIdentifier = "en_US_POSIX")
        timeZone = requireNotNull(NSTimeZone.timeZoneWithName("Europe/Chisinau"))
        dateFormat = pattern
        lenient = false
    }

    private fun format(millis: Long, pattern: String) =
        formatter(pattern).stringFromDate(NSDate.dateWithTimeIntervalSince1970(millis / 1000.0))

    fun chisinauDate(epochMillis: Long) = format(epochMillis, "yyyy-MM-dd")
    fun chisinauHm(epochMillis: Long) = format(epochMillis, "HH:mm")
    fun todayChisinau() = chisinauDate(Clock.System.now().toEpochMilliseconds())
    fun addDays(iso: String, days: Int) = parseSchoolDate(iso).plusDays(days.toLong()).toString()
    fun weekStart(iso: String) = addDays(iso, 1 - parseSchoolDate(iso).isoWeekday)

    private fun makeDate(year: Int, month: Int, day: Int): String? {
        if (year !in 1..9999) return null
        val iso = listOf(year, month, day).mapIndexed { i, value ->
            value.toString().padStart(if (i == 0) 4 else 2, '0')
        }.joinToString("-")
        return runCatching { parseSchoolDate(iso).toString() }.getOrNull()
    }

    private val ISO_DATE_RE = Regex("""(\d{4})-(\d{2})-(\d{2})""")
    private val DATE_RE = Regex("""(\d{1,2})[./-](\d{1,2})(?:[./-](\d{2,4}))?""")
    private val FULL_DATE_RE = Regex("""\d{1,2}[./-]\d{1,2}[./-]\d{2,4}|\d{4}-\d{2}-\d{2}""")
    private val EVENT_TIME_RE =
        Regex("""^(\d{4})-(\d{2})-(\d{2})(?:[T ](\d{2}):(\d{2})(?::(\d{2})(?:\.\d+)?)?)?(Z|[+-]\d{2}(?::?\d{2})?)?$""")

    fun parseDate(text: String?, todayIso: String = todayChisinau()): String? {
        if (text.isNullOrBlank()) return null

        val isoMatch = ISO_DATE_RE.find(text)
        if (isoMatch != null) {
            val y = isoMatch.groupValues[1].toIntOrNull() ?: return null
            val m = isoMatch.groupValues[2].toIntOrNull() ?: return null
            val d = isoMatch.groupValues[3].toIntOrNull() ?: return null
            return makeDate(y, m, d)
        }

        val dmyMatch = DATE_RE.find(text) ?: return null
        val day = dmyMatch.groupValues[1].toIntOrNull() ?: return null
        val month = dmyMatch.groupValues[2].toIntOrNull() ?: return null
        val rawYear = dmyMatch.groupValues[3]
        if (rawYear.isNotEmpty()) {
            var year = rawYear.toIntOrNull() ?: return null
            if (year < 100) year += 2000
            return makeDate(year, month, day)
        }

        val todayDate = try {
            parseSchoolDate(todayIso)
        } catch (_: IllegalArgumentException) {
            return null
        }
        val currentYear = todayIso.take(4).toInt()
        val candidateIso = makeDate(currentYear, month, day) ?: return null
        val candidateDate = parseSchoolDate(candidateIso)
        return if (candidateDate.epochDay > todayDate.epochDay + 7) {
            makeDate(currentYear - 1, month, day)
        } else {
            candidateIso
        }
    }

    /**
     * Accepts only strings that carry a full date with year (`DD.MM.YYYY` or `YYYY-MM-DD`),
     * so a decimal mark like `"9.5"` is never misread as May 9.
     *
     * Mirrors `parseFullDate(text)` in `web/server.js:311-314`.
     */
    fun parseFullDate(text: String?): String? =
        if (!text.isNullOrBlank() && FULL_DATE_RE.containsMatchIn(text)) {
            parseDate(text)
        } else {
            null
        }

    /**
     * Parses a FullCalendar event timestamp into epoch milliseconds; naive timestamps without
     * a timezone offset are interpreted in `Europe/Chisinau`.
     *
     * Mirrors `parseEventTime(raw)` in `web/server.js:934-947`.
     */
    fun parseEventTime(raw: String?): Long? {
        if (raw.isNullOrBlank()) return null
        val match = EVENT_TIME_RE.matchEntire(raw.trim()) ?: return null
        val year = match.groupValues[1].toIntOrNull() ?: return null
        val month = match.groupValues[2].toIntOrNull() ?: return null
        val day = match.groupValues[3].toIntOrNull() ?: return null
        val hour = match.groupValues[4].takeIf { it.isNotEmpty() }?.toIntOrNull() ?: 0
        val minute = match.groupValues[5].takeIf { it.isNotEmpty() }?.toIntOrNull() ?: 0
        val second = match.groupValues[6].takeIf { it.isNotEmpty() }?.toIntOrNull() ?: 0

        if (makeDate(year, month, day) == null || hour !in 0..23 || minute !in 0..59 || second !in 0..59) {
            return null
        }

        val tzToken = match.groupValues[7]
        val hm = listOf(hour, minute, second).joinToString(":") { it.toString().padStart(2, '0') }
        val wall = requireNotNull(makeDate(year, month, day)) + "T" + hm
        if (tzToken.isEmpty()) {
            val date = formatter("yyyy-MM-dd'T'HH:mm:ss").dateFromString(wall) ?: return null
            return (date.timeIntervalSince1970 * 1000).toLong()
        }
        val utcMillis = Instant.parse(wall + "Z").toEpochMilliseconds()
        if (tzToken == "Z") return utcMillis
        val sign = if (tzToken.startsWith("-")) -1 else 1
        val digits = tzToken.substring(1).replace(":", "")
        val offsetHours = digits.substring(0, 2).toIntOrNull() ?: return null
        val offsetMinutes = if (digits.length >= 4) digits.substring(2, 4).toIntOrNull() ?: 0 else 0
        val totalOffsetSeconds = sign * (offsetHours * 3600 + offsetMinutes * 60)
        return utcMillis - totalOffsetSeconds * 1000L
    }

    /**
     * Infers the semester (`1` for Sep–Dec, `2` for Jan–Aug) from an ISO date or returns [fallback].
     * Mirrors `inferSemester(isoDay, fallback)` in `web/server.js:316-319`.
     */
    fun inferSemester(isoDay: String?, fallback: Int? = null): Int? {
        if (isoDay.isNullOrBlank() || isoDay.length < 7) return fallback
        val month = isoDay.substring(5, 7).toIntOrNull() ?: return fallback
        return if (month >= 9) 1 else 2
    }

    /**
     * Infers semester for an absence record (`1` for Sep–Dec, `2` for Jan–Aug), preferring [explicitSemester]
     * when it is `1` or `2`.
     * Mirrors `inferAbsenceSemester(isoDay, explicitSemester)` in `web/server.js:1031-1039`.
     */
    fun inferAbsenceSemester(isoDay: String?, explicitSemester: Int? = null): Int {
        if (explicitSemester == 1 || explicitSemester == 2) return explicitSemester
        if (isoDay.isNullOrBlank() || isoDay.length < 7) return 1
        val month = isoDay.substring(5, 7).toIntOrNull() ?: return 1
        return when (month) {
            in 9..12 -> 1
            in 1..8 -> 2
            else -> 1
        }
    }
}
