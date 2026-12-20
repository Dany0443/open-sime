package md.sime.opensime.core.i18n

internal data class SchoolDate(val dayOfMonth: Int, val monthValue: Int, val isoWeekday: Int, val epochDay: Int)

internal expect fun parseSchoolDate(iso: String): SchoolDate
