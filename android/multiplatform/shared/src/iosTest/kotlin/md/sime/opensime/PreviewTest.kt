package md.sime.opensime

import md.sime.opensime.core.data.SampleAgendaRepository
import md.sime.opensime.core.i18n.AppStringCatalog

class PreviewTest {
    @PreviewTestCase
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

    @PreviewTestCase
    fun usesTheFullCatalogIncludingSimpleModeAndPluralForms() {
        check(AppStringCatalog.ro.marksLabel(simpleMode = true) == "Notele mele")
        check(AppStringCatalog.ru.formatLessonCount(2) == "2 урока")
        check(AppStringCatalog.ru.formatLessonCount(5) == "5 уроков")
        check(AppStringCatalog.en.timetableLabel(simpleMode = false) == "Timetable")
    }

    @PreviewTestCase
    fun timetableUsesTheReferenceTimeForEachStudent() {
        val students = PreviewAgenda("en").students
        for (student in students) {
            val rows = student.sections.single { it.title == "Timetable" }.rows
            check(rows.single { "In progress" in it.detail }.detail.contains("08:55"))
            check(rows.count { "Next" in it.detail } == 1)
        }
    }

    @PreviewTestCase
    fun defaultsToRomanianAndMarksTheses() {
        val preview = PreviewAgenda("fr")
        val grades = preview.students.flatMap { student -> student.sections.single { it.title == "Reușita" }.rows }
        check(grades.any { "Teza: " in it.detail })
        check(PreviewAgenda("ru").title.contains("Демо"))
    }
}
