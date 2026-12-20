package md.sime.opensime

import kotlin.test.Test
import md.sime.opensime.core.data.SampleAgendaRepository

class PreviewTest {
    @Test
    fun studentsKeepTheirOwnSubjectsAndGrades() {
        val samples = SampleAgendaRepository.buildDefaultSampleSnapshots()
        val preview = PreviewAgenda("en")
        check(preview.students.size == 2)
        for ((id, snapshot) in samples) {
            val student = preview.students.single { it.studentKey == id.value }
            check(student.name == snapshot.student.fullName)
            val grades = student.sections.single { it.title == "Grades" }
            check(grades.rows.map { it.title } == snapshot.subjectSummaries.map { it.subject })
            check(student.sections.single { it.title == "Homework" }.rows.map { it.detail } ==
                snapshot.homeworkItems.map { it.description })
        }
    }

    @Test
    fun defaultsToRomanianAndMarksTheses() {
        val preview = PreviewAgenda("fr")
        val grades = preview.students.flatMap { student -> student.sections.single { it.title == "Reușita" }.rows }
        check(grades.any { "Teza: " in it.detail })
        check(PreviewAgenda("ru").title.contains("Демо"))
    }
}
