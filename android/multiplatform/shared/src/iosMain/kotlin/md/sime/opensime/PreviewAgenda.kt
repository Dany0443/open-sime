package md.sime.opensime

import md.sime.opensime.core.data.SampleAgendaRepository
import md.sime.opensime.core.i18n.AppLanguage
import md.sime.opensime.core.i18n.AppStringCatalog
import md.sime.opensime.core.i18n.AppStrings
import md.sime.opensime.core.i18n.parseSchoolDate
import md.sime.opensime.core.model.AbsenceStatus
import md.sime.opensime.core.model.GradeBand
import md.sime.opensime.core.model.LessonItem
import md.sime.opensime.core.model.DataSourceMode
import md.sime.opensime.core.model.ThesisRequirement
import md.sime.opensime.core.model.TimetablePhase
import md.sime.opensime.core.portal.ChisinauTime
import kotlin.time.Clock
import md.sime.opensime.core.model.LessonStatus
import md.sime.opensime.core.model.MarkItem
import md.sime.opensime.core.model.StudentAgendaSnapshot
import md.sime.opensime.core.model.gradeLocale
import md.sime.opensime.core.model.parseHmToMinutes
import md.sime.opensime.core.model.schoolDay
import md.sime.opensime.feature.subjects.SubjectDetailsData
import md.sime.opensime.feature.subjects.SubjectDetailsKey
import md.sime.opensime.feature.subjects.subjectDetailsFor
import kotlin.time.Duration.Companion.minutes

/** Swift-facing data for the offline host. No shared mutable selection or live portal session. */
class PreviewAgenda(language: String) {
    private val labels = AppStringCatalog.forLanguage(
        AppLanguage.entries.firstOrNull { it.code == language } ?: AppLanguage.RO,
    )
    val title = "${labels.appTitle} · ${labels.samplePreviewBadge}"
    val students = SampleAgendaRepository.buildDefaultSampleSnapshots().map { (id, snapshot) ->
        // The offline fixture includes the full set of its synthetic grades.
        PreviewStudent(snapshot.verifyStudentOwnership(id).copy(gradesCoverageComplete = true), labels)
    }
}

class PreviewStudent internal constructor(private val snapshot: StudentAgendaSnapshot, private val labels: AppStrings) {
    val studentKey = snapshot.studentId.value
    val name = snapshot.student.fullName
    val classLabel = snapshot.student.className
    val semester = snapshot.student.currentSemester
    val absenceTotal = snapshot.absenceSummary.totalCount
    val profile = with(snapshot.student) {
        listOfNotNull(
            labels.subjectClassLabel to className,
            labels.schoolLabel to schoolName,
            labels.classMasterLabel to classMasterName,
            labels.studyYearLabel to academicYear,
            birthDate?.let { labels.birthDateLabel to it },
        ).filter { it.second.isNotBlank() }.map { PreviewRow(it.first, it.second) }
    }
    val teachers = snapshot.teachers.map {
        PreviewRow(it.name, it.subjects.joinToString(" · "), if (it.isClassMaster) labels.classMasterBadge else null)
    }
    private val locale = gradeLocale(labels.language.localeTag)
    private val absences = snapshot.absences.sortedByDescending { it.isoDate }.map {
        val status = when (it.status) {
            AbsenceStatus.EXCUSED -> labels.absStatusExcused
            AbsenceStatus.UNEXCUSED -> labels.absStatusUnexcused
            AbsenceStatus.UNKNOWN -> labels.subjectUnknownStatus
        }
        it.semester to PreviewRow(it.subject, it.isoDate, status)
    }
    private val grades = snapshot.subjectSummaries.map { subject ->
        val key = SubjectDetailsKey(snapshot.studentId, subject.subject)
        val marks = subject.marksForSemester(snapshot.student.currentSemester)
        PreviewRow(
            subject.subject,
            marks.joinToString(" · ") { markLabel(it) }.ifEmpty { labels.emptyMarkText(subject.scale) },
            subjectRows = subjectDetailsFor(snapshot, key)?.let { subjectRows(it) }.orEmpty(),
            badges = marks.map { GradeBadge(it, labels) },
        )
    }

    val absencePeriods = listOf(1, 2).map { period ->
        val summary = snapshot.absencesForSemester(period)
        AbsencePeriod(summary.totalCount, summary.excusedCount, summary.unexcusedCount,
            absences.filter { it.first == period }.map { it.second })
    }

    // Apply the same completeness checks as readyHomeAverage before showing an estimate.
    private fun readyAverage(): String? {
        if (!snapshot.gradesCoverageComplete && snapshot.successfulSyncMillis["grades"] == null) return null
        if (semester !in 1..2) return null
        val subjects = snapshot.subjectSummaries.filter { it.contributesToNumericAverage }
        if (subjects.isEmpty() || subjects.any { subject ->
                subject.marks.any { it.semester !in 1..2 || it.subject != subject.subject } ||
                    subject.marks.map { it.id }.distinct().size != subject.marks.size ||
                    subject.semesterEvidence[semester]?.thesisRequirement == ThesisRequirement.UNKNOWN
            }) return null
        return snapshot.resolveProvisionalGeneralAverage()?.formatted(locale)
    }

    val average = readyAverage()
    val recent = snapshot.recentMarks.map { mark ->
        val subject = grades.singleOrNull { it.title == mark.subject && it.title.isNotBlank() }
        PreviewRow(mark.subject, markLabel(mark), labels.formatShortDate(mark.isoDate),
            subject?.subjectRows.orEmpty(), listOf(GradeBadge(mark, labels)))
    }
    val sections = listOf(
        PreviewSection(labels.tabHome, "house", recent),
        PreviewSection(labels.tabMarks, "graduationcap", grades),
        PreviewSection(labels.tabTimetable, "calendar", day(0).rows),
        PreviewSection(labels.tabAbsences, "person.badge.minus", absences.map { it.second }),
        PreviewSection(labels.tabHomework, "book", snapshot.homeworkItems.map {
            PreviewRow(it.subject, it.description, it.dueIsoDate.ifBlank { labels.noDueDate })
        }),
    )

    private fun markLabel(mark: MarkItem): String =
        if (mark.isThesis) labels.thesisPrefix + mark.value.displayText else mark.value.displayText

    private fun subjectRows(subject: SubjectDetailsData): List<PreviewRow> = buildList {
        subject.teacherName?.let { add(PreviewRow(labels.subjectTeacherLabel, it)) }
        val average = subject.provisionalQualifierAverage?.let(labels::qualifierFullWord)
            ?: subject.provisionalAverage?.formatted(locale)
        if (average != null) add(PreviewRow(labels.subjectAverageEstimate, average))
        for ((period, marks) in listOf(
            labels.semester1Marks to subject.semesterOneGrades,
            labels.semester2Marks to subject.semesterTwoGrades,
            labels.unknownSemesterMarks to subject.unidentifiedPeriodGrades,
        )) {
            for (mark in marks) {
                add(PreviewRow(period, markLabel(mark), mark.topic, badges = listOf(GradeBadge(mark, labels))))
            }
        }
        subject.absenceCounts?.let {
            add(PreviewRow(labels.subjectAbsencesLabel,
                "${labels.subjectAbsExcused} ${it.excused} · ${labels.subjectAbsUnexcused} ${it.unexcused}"))
        }
        // Match the same verified rows shown on the Absences tab. An incomplete
        // semester can have individual records without a reliable subject total.
        val records = absences.mapNotNull { (_, row) -> row.takeIf { it.title == subject.subject } }
        if (records.isEmpty() && subject.absenceCounts == null) {
            add(PreviewRow(labels.subjectAbsencesLabel, labels.subjectAbsencesUnavailable))
        }
        records.forEach {
            add(PreviewRow(labels.subjectAbsencesLabel, labels.formatShortDate(it.detail), it.caption))
        }
        if (subject.stale) add(PreviewRow(labels.subjectSavedDataStale, ""))
        subject.homework.forEach {
            add(PreviewRow(labels.subjectHomeworkLabel, it.description, it.dueIsoDate))
        }
    }

    fun day(offset: Int): AgendaDay = dayAt(offset, Clock.System.now().toEpochMilliseconds())

    private fun dayAt(offset: Int, now: Long): AgendaDay {
        val live = snapshot.dataSourceMode == DataSourceMode.LIVE_PORTAL
        val today = if (live) ChisinauTime.chisinauDate(now) else snapshot.referenceIsoDate
        val date = ChisinauTime.addDays(today, offset)
        val time = if (live) ChisinauTime.chisinauHm(now) else snapshot.referenceTimeHm
        val minute = parseHmToMinutes(time) ?: 0
        val day = snapshot.schoolDay(date, minute.minutes)
        val rows = day.lessons.map { lesson ->
            val status = if (offset != 0) null else when (lesson.status) {
                LessonStatus.LIVE_NOW -> labels.liveBadge
                LessonStatus.NEXT_UP -> labels.nextBadge
                LessonStatus.COMPLETED -> labels.pastBadge
                LessonStatus.UPCOMING -> null
            }
            // schoolDay has checked both bounds and discarded invalid schedules.
            val start = requireNotNull(lesson.startMinutesOfDay)
            val duration = requireNotNull(lesson.endMinutesOfDay) - start
            val progress = if (offset == 0) ((minute - start).toDouble() / duration).coerceIn(0.0, 1.0) else 0.0
            val interval = "${lesson.startTime} – ${lesson.endTime}"
            PreviewRow(lesson.subject, listOfNotNull(interval, lesson.room.takeIf { it.isNotBlank() }, status)
                .joinToString(" · "), listOfNotNull(lesson.teacherName, lesson.topic, lesson.homeworkSummary)
                .filter { it.isNotBlank() }.joinToString(" · "), lesson = lesson,
                duration = duration, progress = progress)
        }
        val sync = snapshot.successfulSyncMillis["timetable"]
        val stale = snapshot.stale || live && (sync == null || now < sync || now - sync >= 900_000)
        val focus = if (offset == 0) day.active ?: day.next else null
        val countdown = if (focus == null) null else day.remainingMinutes?.let {
            val template = if (day.active != null) labels.timeLeftTemplate else labels.startsAtInTemplate
            template.replace("{time}", labels.formatMinutes(it)).replace("{start}", focus.startTime)
        }
        val selected = parseSchoolDate(date)
        val week = (1..7).map { weekday ->
            val distance = weekday - selected.isoWeekday
            val cell = selected.plusDays(distance.toLong())
            val short = labels.weekdaysShort.getOrNull(weekday - 1) ?: labels.weekdaysLong[weekday - 1].take(3)
            WeekDate(offset + distance, short,
                cell.dayOfMonth.toString(), labels.formatLongDate(cell.toString()))
        }
        val tomorrow = if (offset == 0 && (day.phase == TimetablePhase.AFTER_LAST ||
                day.phase == TimetablePhase.NO_LESSONS)) dayAt(1, now) else null
        return AgendaDay(labels.formatLongDate(date), day.phase == TimetablePhase.UNAVAILABLE,
            stale, rows, rows.getOrNull(day.lessons.indexOfFirst { it.id == focus?.id }),
            week, countdown, tomorrow)
    }
}

class AgendaDay internal constructor(
    val date: String, val unavailable: Boolean, val stale: Boolean,
    val rows: List<PreviewRow>, val focus: PreviewRow?,
    val week: List<WeekDate>, val countdown: String?, val tomorrow: AgendaDay?,
)

class WeekDate internal constructor(
    val offset: Int, val weekday: String, val number: String, val label: String,
)

class GradeBadge internal constructor(mark: MarkItem, labels: AppStrings) {
    val date = labels.formatShortDate(mark.isoDate)
    val value = mark.value.displayText
    val thesis = mark.isThesis
    val band = GradeBand.fromMark(mark)
}

class AbsencePeriod internal constructor(
    val total: Int, val excused: Int, val unexcused: Int, val rows: List<PreviewRow>,
) {
    val groups = rows.groupBy { it.title }
        .map { AbsenceGroup(it.key, it.value) }
        .sortedWith(compareByDescending<AbsenceGroup> { it.rows.size }.thenBy { it.title })
}

class AbsenceGroup internal constructor(val title: String, val rows: List<PreviewRow>)

class PreviewSection internal constructor(val title: String, val symbol: String, val rows: List<PreviewRow>)

class PreviewRow internal constructor(
    val title: String,
    val detail: String,
    val caption: String? = null,
    val subjectRows: List<PreviewRow> = emptyList(),
    val badges: List<GradeBadge> = emptyList(),
    val lesson: LessonItem? = null,
    val duration: Int = 0,
    val progress: Double = 0.0,
) {
    // Avoid bridging an entire Kotlin list to Swift just to draw a disclosure indicator.
    val opensSubject = subjectRows.isNotEmpty()
    val live = lesson?.status == LessonStatus.LIVE_NOW
    val next = lesson?.status == LessonStatus.NEXT_UP
}
