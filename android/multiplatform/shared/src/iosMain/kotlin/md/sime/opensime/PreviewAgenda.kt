package md.sime.opensime

import md.sime.opensime.core.data.SampleAgendaRepository
import md.sime.opensime.core.i18n.AppStrings
import md.sime.opensime.core.model.GradeLocale
import md.sime.opensime.core.model.StudentAgendaSnapshot

/** Swift-facing data for the offline host. No shared mutable selection or live portal session. */
class PreviewAgenda(language: String) {
    private val labels = AppStrings.forLanguage(language)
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
                PreviewRow(estimate.formatted(GradeLocale(labels.localeTag)), snapshot.referenceIsoDate),
            ))
        },
        PreviewSection(labels.tabMarks, snapshot.subjectSummaries.map { subject ->
            val marks = subject.marksForSemester(snapshot.student.currentSemester)
            PreviewRow(subject.subject, marks.joinToString(" · ") { mark ->
                if (mark.isThesis) labels.thesisPrefix + mark.value.displayText else mark.value.displayText
            })
        }),
        PreviewSection(labels.tabTimetable, snapshot.todayLessons.map {
            PreviewRow(it.subject, "${it.startTime} – ${it.endTime} · ${it.room}")
        }),
        PreviewSection(labels.tabAbsences, snapshot.absences.map { PreviewRow(it.subject, it.isoDate) }),
        PreviewSection(labels.tabHomework, snapshot.homeworkItems.map { PreviewRow(it.subject, it.description) }),
    ).filter { it.rows.isNotEmpty() }
}

class PreviewSection internal constructor(val title: String, val rows: List<PreviewRow>)
class PreviewRow internal constructor(val title: String, val detail: String)
