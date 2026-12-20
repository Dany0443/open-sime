package md.sime.opensime

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import kotlinx.coroutines.delay
import md.sime.opensime.core.i18n.SchoolDate
import md.sime.opensime.core.i18n.parseSchoolDate
import md.sime.opensime.core.model.DataSourceMode
import md.sime.opensime.core.model.StudentAgendaSnapshot
import md.sime.opensime.core.model.lessonsOn
import md.sime.opensime.core.model.parseHmToMinutes
import md.sime.opensime.core.model.schoolDay
import platform.Foundation.NSDate
import platform.Foundation.NSDateFormatter
import platform.Foundation.NSLocale
import platform.Foundation.NSTimeZone
import platform.Foundation.timeIntervalSince1970
import platform.Foundation.timeZoneWithName
import kotlin.time.Duration.Companion.minutes

internal class LessonState(snapshot: StudentAgendaSnapshot, val date: SchoolDate, val minute: Int, now: Long?) {
    private val day = snapshot.schoolDay(date.toString(), minute.minutes)
    val today = day.lessons
    val phase = day.phase
    val active = day.active
    val next = day.next
    val remainingMinutes = day.remainingMinutes
    val tomorrow = snapshot.lessonsOn(date.plusDays(1).toString())
    private val sync = snapshot.successfulSyncMillis["timetable"]
    val isStale = snapshot.stale || now != null && (sync == null || now < sync || now - sync >= 900_000)
}

@Composable
internal fun rememberTimetable(snapshot: StudentAgendaSnapshot): LessonState {
    if (snapshot.dataSourceMode == DataSourceMode.SAMPLE_PREVIEW) {
        return remember(snapshot) {
            LessonState(snapshot, parseSchoolDate(snapshot.referenceIsoDate),
                requireNotNull(parseHmToMinutes(snapshot.referenceTimeHm)), null)
        }
    }
    val clock = remember {
        NSDateFormatter().apply {
            locale = NSLocale(localeIdentifier = "en_US_POSIX")
            timeZone = requireNotNull(NSTimeZone.timeZoneWithName("Europe/Chisinau"))
            dateFormat = "yyyy-MM-dd HH:mm"
        }
    }
    val now by produceState(NSDate(), snapshot.studentId) {
        while (true) {
            value = NSDate()
            delay(60_000 - (value.timeIntervalSince1970 * 1000).toLong().mod(60_000L))
        }
    }
    return remember(snapshot, now) {
        val time = clock.stringFromDate(now)
        LessonState(snapshot, parseSchoolDate(time.substringBefore(' ')),
            requireNotNull(parseHmToMinutes(time.substringAfter(' '))), (now.timeIntervalSince1970 * 1000).toLong())
    }
}
