package md.sime.opensime.core.i18n

import kotlin.time.Instant

// The input is a calendar date. UTC midnight makes day differences independent of DST.
internal actual fun parseSchoolDate(iso: String): SchoolDate {
    require(iso.length == 10)
    val day = (Instant.parse("${iso}T00:00:00Z").epochSeconds / 86_400).toInt()
    // 1970-01-01 was a Thursday, ISO weekday 4.
    return SchoolDate(iso.takeLast(2).toInt(), iso.substring(5, 7).toInt(), (day + 3).mod(7) + 1, day)
}
