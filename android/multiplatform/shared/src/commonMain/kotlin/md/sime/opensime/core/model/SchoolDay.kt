package md.sime.opensime.core.model

import kotlin.time.Duration
import kotlin.time.Duration.Companion.minutes

/** No period-number or duration heuristic: the portal does not identify official breaks. */
enum class TimetablePhase { BEFORE_FIRST, ACTIVE, BETWEEN_LESSONS, AFTER_LAST, NO_LESSONS, UNAVAILABLE }

internal data class SchoolDay(
    val phase: TimetablePhase,
    val lessons: List<LessonItem>,
    val active: LessonItem?,
    val next: LessonItem?,
    val remainingMinutes: Int?,
)

/** Only an explicitly loaded empty day establishes that there are no lessons. */
internal fun StudentAgendaSnapshot.lessonsOn(iso: String): List<LessonItem>? {
    val source = lessonsByDate[iso]
        ?: weekDayIsoDates.indexOf(iso).takeIf { it >= 0 }
            ?.let { weekLessonsByDay[it]?.takeIf(List<LessonItem>::isNotEmpty) }
        ?: todayLessons.takeIf { iso == referenceIsoDate && it.isNotEmpty() }
        ?: return null
    for (lesson in source) {
        val start = lesson.startMinutesOfDay ?: return null
        val end = lesson.endMinutesOfDay ?: return null
        if (end <= start) return null
    }
    return source.sortedBy { it.startMinutesOfDay }
}

internal fun StudentAgendaSnapshot.schoolDay(iso: String, elapsed: Duration): SchoolDay {
    val raw = lessonsOn(iso)
    val nextId = raw?.firstOrNull { it.startMinutesOfDay!!.minutes > elapsed }?.id
    val lessons = raw.orEmpty().map { lesson ->
        lesson.copy(status = when {
            elapsed >= lesson.endMinutesOfDay!!.minutes -> LessonStatus.COMPLETED
            elapsed >= lesson.startMinutesOfDay!!.minutes -> LessonStatus.LIVE_NOW
            lesson.id == nextId -> LessonStatus.NEXT_UP
            else -> LessonStatus.UPCOMING
        })
    }
    val active = lessons.firstOrNull { it.status == LessonStatus.LIVE_NOW }
    val next = lessons.firstOrNull { it.status == LessonStatus.NEXT_UP }
    val phase = when {
        raw == null -> TimetablePhase.UNAVAILABLE
        lessons.isEmpty() -> TimetablePhase.NO_LESSONS
        active != null -> TimetablePhase.ACTIVE
        next == null -> TimetablePhase.AFTER_LAST
        lessons.any { it.status == LessonStatus.COMPLETED } -> TimetablePhase.BETWEEN_LESSONS
        else -> TimetablePhase.BEFORE_FIRST
    }
    val target = active?.endMinutesOfDay ?: next?.startMinutesOfDay
    val remaining = target?.let { (((it.minutes - elapsed).inWholeMilliseconds + 59_999) / 60_000).toInt() }
    return SchoolDay(phase, lessons, active, next, remaining)
}
