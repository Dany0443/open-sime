package md.sime.opensime

import md.sime.opensime.core.data.SampleAgendaRepository
import md.sime.opensime.core.i18n.AppLanguage
import md.sime.opensime.core.i18n.AppStringCatalog
import md.sime.opensime.core.i18n.AppStrings
import md.sime.opensime.core.model.AbsenceStatus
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
        PreviewStudent(snapshot.verifyStudentOwnership(id), labels)
    }
}

class PreviewStudent internal constructor(private val snapshot: StudentAgendaSnapshot, private val labels: AppStrings) {
    val studentKey = snapshot.studentId.value
    val name = snapshot.student.fullName
    val classLabel = snapshot.student.className
    val semester = snapshot.student.currentSemester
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
    private val grades = snapshot.subjectSummaries.map { subject ->
        val key = SubjectDetailsKey(snapshot.studentId, subject.subject)
        val marks = subject.marksForSemester(snapshot.student.currentSemester)
        PreviewRow(
            subject.subject,
            marks.joinToString(" · ") { markLabel(it) }.ifEmpty { labels.emptyMarkText(subject.scale) },
            subjectRows = subjectDetailsFor(snapshot, key)?.let { subjectRows(it) }.orEmpty(),
        )
    }

    private val absences = snapshot.absences.sortedByDescending { it.isoDate }.map {
        val status = when (it.status) {
            AbsenceStatus.EXCUSED -> labels.absStatusExcused
            AbsenceStatus.UNEXCUSED -> labels.absStatusUnexcused
            AbsenceStatus.UNKNOWN -> labels.subjectUnknownStatus
        }
        it.semester to PreviewRow(it.subject, it.isoDate, status)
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
    val sections = listOf(
        PreviewSection(labels.tabHome, "house", buildList {
            average?.let {
                add(PreviewRow(labels.generalAverageEstimated, it, snapshot.referenceIsoDate))
            }
            for (mark in snapshot.recentMarks) {
                val subject = grades.singleOrNull { it.title == mark.subject && it.title.isNotBlank() }
                add(PreviewRow(mark.subject, markLabel(mark), mark.isoDate, subject?.subjectRows.orEmpty()))
            }
        }),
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
                val caption = listOfNotNull(mark.isoDate, mark.topic).joinToString(" · ")
                add(PreviewRow(period, markLabel(mark), caption))
            }
        }
        if (subject.stale) add(PreviewRow(labels.subjectSavedDataStale, ""))
        subject.absenceCounts?.let {
            add(PreviewRow(labels.subjectAbsencesLabel,
                "${labels.subjectAbsExcused} ${it.excused} · ${labels.subjectAbsUnexcused} ${it.unexcused}"))
        }
        subject.absenceRecords?.forEach {
            val status = when (it.status) {
                AbsenceStatus.EXCUSED -> labels.absStatusExcused
                AbsenceStatus.UNEXCUSED -> labels.absStatusUnexcused
                AbsenceStatus.UNKNOWN -> labels.subjectUnknownStatus
            }
            add(PreviewRow(labels.subjectAbsencesLabel, it.isoDate, status))
        }
        subject.timetable.forEach {
            val weekday = labels.weekdaysLong.getOrNull(it.dayOfWeekIndex).orEmpty()
            add(PreviewRow(labels.subjectScheduleLabel, "$weekday ${it.startTime} – ${it.endTime}", it.room))
        }
        subject.homework.forEach {
            add(PreviewRow(labels.subjectHomeworkLabel, it.description, it.dueIsoDate))
        }
    }

    fun day(offset: Int): AgendaDay {
        val live = snapshot.dataSourceMode == DataSourceMode.LIVE_PORTAL
        val now = Clock.System.now().toEpochMilliseconds()
        val today = if (live) ChisinauTime.chisinauDate(now) else snapshot.referenceIsoDate
        val date = ChisinauTime.addDays(today, offset)
        val time = if (live) ChisinauTime.chisinauHm(now) else snapshot.referenceTimeHm
        val day = snapshot.schoolDay(date, (parseHmToMinutes(time) ?: 0).minutes)
        val rows = day.lessons.map { lesson ->
            val status = if (offset != 0) null else when (lesson.status) {
                LessonStatus.LIVE_NOW -> labels.liveBadge
                LessonStatus.NEXT_UP -> labels.nextBadge
                LessonStatus.COMPLETED -> labels.pastBadge
                LessonStatus.UPCOMING -> null
            }
            val interval = "${lesson.startTime} – ${lesson.endTime}"
            PreviewRow(lesson.subject, listOfNotNull(interval, lesson.room.takeIf { it.isNotBlank() }, status)
                .joinToString(" · "), listOfNotNull(lesson.teacherName, lesson.topic, lesson.homeworkSummary)
                .filter { it.isNotBlank() }.joinToString(" · "))
        }
        val sync = snapshot.successfulSyncMillis["timetable"]
        val stale = snapshot.stale || live && (sync == null || now < sync || now - sync >= 900_000)
        val focus = day.active ?: day.next
        return AgendaDay(labels.formatLongDate(date), day.phase == TimetablePhase.UNAVAILABLE,
            stale, rows, rows.getOrNull(day.lessons.indexOfFirst { it.id == focus?.id }))
    }
}

class AgendaDay internal constructor(
    val date: String, val unavailable: Boolean, val stale: Boolean,
    val rows: List<PreviewRow>, val focus: PreviewRow?,
)

class AbsencePeriod internal constructor(
    val total: Int, val excused: Int, val unexcused: Int, val rows: List<PreviewRow>,
)

class PreviewSection internal constructor(val title: String, val symbol: String, val rows: List<PreviewRow>)

class PreviewRow internal constructor(
    val title: String,
    val detail: String,
    val caption: String? = null,
    val subjectRows: List<PreviewRow> = emptyList(),
) {
    // Avoid bridging an entire Kotlin list to Swift just to draw a disclosure indicator.
    val opensSubject = subjectRows.isNotEmpty()
}
