package md.sime.opensime.core.model

import java.time.Clock
import java.time.Duration
import java.time.LocalDate
import java.time.ZoneId
import kotlin.time.Duration.Companion.nanoseconds

data class TimetableState(
    val date: LocalDate,
    val phase: TimetablePhase,
    val today: List<LessonItem>,
    val active: LessonItem?,
    val next: LessonItem?,
    val remainingMinutes: Int?,
    val tomorrow: List<LessonItem>?,
    val isStale: Boolean,
) {
    companion object {
        fun derive(
            snapshot: StudentAgendaSnapshot,
            clock: Clock,
            zone: ZoneId = ZoneId.of("Europe/Chisinau"),
        ): TimetableState {
            val now = clock.instant()
            val date = now.atZone(zone).toLocalDate()
            val elapsed = Duration.between(date.atStartOfDay(zone).toInstant(), now).toNanos().nanoseconds
            val day = snapshot.schoolDay(date.toString(), elapsed)
            val synced = snapshot.successfulSyncMillis["timetable"]
            val stale = snapshot.stale || synced == null || now.toEpochMilli() < synced ||
                now.toEpochMilli() - synced >= 15 * 60_000L
            return TimetableState(
                date, day.phase, day.lessons, day.active, day.next, day.remainingMinutes,
                snapshot.lessonsOn(date.plusDays(1).toString()), stale,
            )
        }
    }
}
