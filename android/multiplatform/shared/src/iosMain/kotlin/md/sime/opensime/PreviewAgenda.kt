package md.sime.opensime

import md.sime.opensime.core.data.SampleAgendaRepository
import md.sime.opensime.core.i18n.AppLanguage
import md.sime.opensime.core.i18n.AppStringCatalog
import md.sime.opensime.core.i18n.AppStrings
import md.sime.opensime.core.model.AbsenceStatus
import md.sime.opensime.core.model.LessonStatus
import md.sime.opensime.core.model.MarkItem
import md.sime.opensime.core.model.StudentAgendaSnapshot
import md.sime.opensime.core.model.gradeLocale
import md.sime.opensime.core.model.parseHmToMinutes
import md.sime.opensime.core.model.schoolDay
import md.sime.opensime.feature.subjects.SubjectDetailsData
import md.sime.opensime.feature.subjects.SubjectDetailsKey
import md.sime.opensime.feature.subjects.subjectDetailsFor
import md.sime.opensime.feature.subjects.subjectDetailsKeyForMark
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

class PreviewStudent internal constructor(snapshot: StudentAgendaSnapshot, private val labels: AppStrings) {
    val studentKey = snapshot.studentId.value
    val name = snapshot.student.fullName
    val classLabel = snapshot.student.className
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

    val sections = listOf(
        PreviewSection(labels.tabHome, "house", buildList {
            snapshot.resolveProvisionalGeneralAverage()?.let {
                add(PreviewRow(labels.generalAverageEstimated, it.formatted(locale), snapshot.referenceIsoDate))
            }
            for (mark in snapshot.recentMarks) {
                val key = subjectDetailsKeyForMark(snapshot, mark)
                val subject = grades.singleOrNull { it.title == key?.subjectLabel }
                add(PreviewRow(mark.subject, markLabel(mark), mark.isoDate, subject?.subjectRows.orEmpty()))
            }
        }),
        PreviewSection(labels.tabMarks, "graduationcap", grades),
        PreviewSection(labels.tabTimetable, "calendar", timetable(snapshot)),
        PreviewSection(labels.tabAbsences, "person.badge.minus", snapshot.absences.map {
            val status = when (it.status) {
                AbsenceStatus.EXCUSED -> labels.absStatusExcused
                AbsenceStatus.UNEXCUSED -> labels.absStatusUnexcused
                AbsenceStatus.UNKNOWN -> labels.subjectUnknownStatus
            }
            PreviewRow(it.subject, it.isoDate, status)
        }),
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
        subject.homework.forEach {
            add(PreviewRow(labels.subjectHomeworkLabel, it.description, it.dueIsoDate))
        }
    }

    private fun timetable(snapshot: StudentAgendaSnapshot): List<PreviewRow> {
        val time = parseHmToMinutes(snapshot.referenceTimeHm) ?: return emptyList()
        val day = snapshot.schoolDay(snapshot.referenceIsoDate, time.minutes)
        return day.lessons.map { lesson ->
            val status = when (lesson.status) {
                LessonStatus.LIVE_NOW -> labels.liveBadge
                LessonStatus.NEXT_UP -> labels.nextBadge
                LessonStatus.COMPLETED -> labels.pastBadge
                LessonStatus.UPCOMING -> null
            }
            val interval = "${lesson.startTime} – ${lesson.endTime}"
            PreviewRow(lesson.subject, listOfNotNull(interval, lesson.room, status).joinToString(" · "), lesson.topic)
        }
    }
}

class PreviewSection internal constructor(val title: String, val symbol: String, val rows: List<PreviewRow>)

class PreviewRow internal constructor(
    val title: String,
    val detail: String,
    val caption: String? = null,
    val subjectRows: List<PreviewRow> = emptyList(),
)
