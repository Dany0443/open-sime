package md.sime.opensime.core.i18n

import java.time.LocalDate

internal actual fun parseSchoolDate(iso: String): SchoolDate = LocalDate.parse(iso).run {
    SchoolDate(dayOfMonth, monthValue, dayOfWeek.value, toEpochDay().toInt())
}
