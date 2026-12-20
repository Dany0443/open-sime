package md.sime.opensime.core.i18n

internal data class SchoolDate(val dayOfMonth: Int, val monthValue: Int, val isoWeekday: Int, val epochDay: Int) {
    override fun toString() = kotlin.time.Instant.fromEpochSeconds(epochDay * 86_400L).toString().substringBefore('T')
    fun plusDays(days: Long) = parseSchoolDate(kotlin.time.Instant.fromEpochSeconds(
        (epochDay + days) * 86_400L,
    ).toString().substringBefore('T'))
    fun minusDays(days: Long) = plusDays(-days)
    fun plusWeeks(weeks: Long) = plusDays(weeks * 7)
}

internal expect fun parseSchoolDate(iso: String): SchoolDate
