package md.sime.opensime

import md.sime.opensime.core.data.SampleAgendaRepository
import md.sime.opensime.core.i18n.AppLanguage
import md.sime.opensime.core.i18n.AppStringCatalog
import md.sime.opensime.core.i18n.AppStrings
import md.sime.opensime.core.model.LessonStatus
import md.sime.opensime.core.model.StudentAgendaSnapshot
import md.sime.opensime.core.model.gradeLocale
import md.sime.opensime.core.model.parseHmToMinutes
import md.sime.opensime.core.model.schoolDay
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

class PreviewStudent internal constructor(snapshot: StudentAgendaSnapshot, labels: AppStrings) {
    val studentKey = snapshot.studentId.value
    val name = snapshot.student.fullName
    val classLabel = snapshot.student.className
    val sections = listOfNotNull(
        snapshot.resolveProvisionalGeneralAverage()?.let { estimate ->
            PreviewSection(labels.generalAverageEstimated, listOf(
                PreviewRow(estimate.formatted(gradeLocale(labels.language.localeTag)), snapshot.referenceIsoDate),
            ))
        },
        PreviewSection(labels.tabMarks, snapshot.subjectSummaries.map { subject ->
            val marks = subject.marksForSemester(snapshot.student.currentSemester)
            PreviewRow(subject.subject, marks.joinToString(" · ") { mark ->
                if (mark.isThesis) labels.thesisPrefix + mark.value.displayText else mark.value.displayText
            })
        }),
        parseHmToMinutes(snapshot.referenceTimeHm)?.let { time ->
            val day = snapshot.schoolDay(snapshot.referenceIsoDate, time.minutes)
            PreviewSection(labels.tabTimetable, day.lessons.map { lesson ->
                val status = when (lesson.status) {
                    LessonStatus.LIVE_NOW -> labels.liveBadge
                    LessonStatus.NEXT_UP -> labels.nextBadge
                    LessonStatus.COMPLETED -> labels.pastBadge
                    LessonStatus.UPCOMING -> null
                }
                val interval = "${lesson.startTime} – ${lesson.endTime}"
                PreviewRow(lesson.subject, listOfNotNull(interval, lesson.room, status).joinToString(" · "))
            })
        },
        PreviewSection(labels.tabAbsences, snapshot.absences.map { PreviewRow(it.subject, it.isoDate) }),
        PreviewSection(labels.tabHomework, snapshot.homeworkItems.map { PreviewRow(it.subject, it.description) }),
    ).filter { it.rows.isNotEmpty() }
}

class PreviewSection internal constructor(val title: String, val rows: List<PreviewRow>)
class PreviewRow internal constructor(val title: String, val detail: String)
