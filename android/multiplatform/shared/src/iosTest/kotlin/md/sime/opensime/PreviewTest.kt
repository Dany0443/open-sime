package md.sime.opensime

import md.sime.opensime.core.data.SampleAgendaRepository
import md.sime.opensime.core.i18n.AppStringCatalog
import md.sime.opensime.core.model.GradeBand
import md.sime.opensime.core.model.MarkValue
import md.sime.opensime.core.model.gradeLocale

class PreviewTest {
    @PreviewTestCase
    fun calendarLabelsHandleLeapDaysAndInvalidPortalDates() {
        val en = AppStringCatalog.en
        check(en.formatRelativeDay("2024-03-01", "2024-02-29") == en.tomorrow)
        check(en.formatRelativeDay("2024-02-28", "2024-02-29") == en.yesterday)
        check(en.formatLongDate("2024-02-29").startsWith(en.weekdaysLong[3]))
        check(en.formatLongDate("2023-02-29") == "2023-02-29")
        check(en.formatAverage(8.5) == "8.50")
        check(AppStringCatalog.ro.formatAverage(8.5) == "8,50")
    }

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
    fun homeAndGradesOpenTheSameStudentSpecificSubject() {
        val preview = PreviewAgenda("en")
        val samples = SampleAgendaRepository.buildDefaultSampleSnapshots()
        for (student in preview.students) {
            val snapshot = samples.values.single { it.studentId.value == student.studentKey }
            check(student.sections.map { it.title } ==
                listOf("Home", "Grades", "Timetable", "Absences", "Homework"))
            val math = student.sections.single { it.title == "Grades" }.rows.single { it.title == "Matematica" }
            val recent = student.sections.single { it.title == "Home" }.rows.single { it.title == math.title }
            check(recent.subjectRows == math.subjectRows)
            val summary = snapshot.subjectSummaries.single { it.subject == math.title }
            check(math.subjectRows.single { it.title == "Teacher" }.detail == summary.teacherName)
            check(math.subjectRows.single { it.title == "Estimate" }.detail ==
                summary.resolveProvisionalSemesterAverage(1)!!.formatted(gradeLocale("en-US")))
            check(student.sections.single { it.title == "Homework" }.rows.map { it.caption } ==
                snapshot.homeworkItems.map { it.dueIsoDate })
        }
    }

    @PreviewTestCase
    fun subjectDetailsKeepThesesSeparateAndExcludeDescriptorsFromAverages() {
        val upper = PreviewAgenda("en").students.single {
            it.studentKey == SampleAgendaRepository.STUDENT_ELEVENTH_GRADE.value
        }
        val grades = upper.sections.single { it.title == "Grades" }.rows
        val cs = grades.single { it.title == "Informatica" }.subjectRows
        check(cs.single { it.title == "Estimate" }.detail == "10.00")
        check(cs.count { it.detail == "Thesis: 10" } == 1)
        val civic = grades.single { it.title == "Educație pentru societate" }
        check(civic.subjectRows.none { it.title == "Estimate" })
        check(upper.sections.single { it.title == "Absences" }.rows.single().caption == "Excused")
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
    fun daySelectionAndProfileStayWithTheirOwner() {
        for (student in PreviewAgenda("en").students) {
            val today = student.day(0)
            check(today.rows.map { it.detail } == student.sections[2].rows.map { it.detail })
            check(today.date != student.day(1).date)
            check(student.day(90).unavailable)
            check(student.profile.any { it.detail == student.classLabel })
            check(student.absencePeriods.sumOf { it.rows.size } == student.sections[3].rows.size)
        }
    }

    @PreviewTestCase
    fun cardsKeepGradeFlagsAndCalendarLabelsWithoutParsingDisplayText() {
        val samples = SampleAgendaRepository.buildDefaultSampleSnapshots()
        for (language in listOf("ro", "ru", "en")) {
            val students = PreviewAgenda(language).students
            for (student in students) {
                val source = samples.values.single { it.studentId.value == student.studentKey }
                check(student.absenceTotal == source.absenceSummary.totalCount)
                val recent = student.recent.map { it.badges.single() }
                check(recent.map { it.value } == source.recentMarks.map { it.value.displayText })
                check(recent.map { it.thesis } == source.recentMarks.map { it.isThesis })
                val today = student.day(0)
                check(today.week.map { it.offset } == (-1..5).toList())
                check(today.week[1].label == today.date)
                check(student.day(-2).week.last().offset == -2)
                check(today.focus?.lesson?.startTime == "08:55")
                check(!today.countdown.isNullOrBlank())
                check(student.day(1).countdown == null)
                check(student.day(1).focus == null)
            }
            check(students.flatMap { it.sections[1].rows }.flatMap { it.badges }.any { it.thesis })
        }
    }

    @PreviewTestCase
    fun condensedCopyKeepsTheLastPhraseTogether() {
        check(AppStringCatalog.ro.compactOnboardingSubtitle.endsWith("\nîntr-un singur loc."))
        check(AppStringCatalog.ro.compactRememberMe == "Ține-mă minte")
        check(AppStringCatalog.en.compactRememberMe == "Remember me")
        for (labels in listOf(AppStringCatalog.ro, AppStringCatalog.en, AppStringCatalog.ru)) {
            check('—' !in labels.compactOnboardingSubtitle)
            check(labels.compactRememberMe.isNotBlank())
        }
    }

    @PreviewTestCase
    fun groupBySubjectRanksCountsAndBreaksTiesByName() {
        val records = listOf("A", "Z", "B", "Z", "B", "Z", "C").map { PreviewRow(it, "") }
        val groups = AbsencePeriod(7, 0, 7, records).groups
        check(groups.map { it.title } == listOf("Z", "B", "A", "C"))
        check(groups.map { it.rows.size } == listOf(3, 2, 1, 1))
        check(AbsencePeriod(0, 0, 0, emptyList()).groups.isEmpty())
    }

    @PreviewTestCase
    fun subjectSheetKeepsDatedMarksAndShowsOnlyMatchingAbsencesWithoutTimetable() {
        val source = SampleAgendaRepository.buildDefaultSampleSnapshots().values.single { it.student.className == "7A" }
        val subject = source.subjectSummaries.first()
        val snapshot = source.copy(
            dataSourceMode = md.sime.opensime.core.model.DataSourceMode.LIVE_PORTAL,
            absences = listOf(source.absences.first().copy(subject = subject.subject), source.absences.last()),
        )
        val rows = PreviewStudent(snapshot, AppStringCatalog.en).sections[1].rows.first().subjectRows
        check(rows.none { it.title == AppStringCatalog.en.subjectScheduleLabel })
        check(rows.filter { it.badges.isNotEmpty() }.all { it.badges.single().date.isNotBlank() })
        val absences = rows.filter { it.title == AppStringCatalog.en.subjectAbsencesLabel }
        check(absences.single().detail == AppStringCatalog.en.formatShortDate(source.absences.first().isoDate))
        check(absences.single().caption == AppStringCatalog.en.absStatusExcused)
        check(rows.indexOf(absences.single()) > rows.indexOfLast { it.badges.isNotEmpty() })
    }

    @PreviewTestCase
    fun gradeBadgesKeepAndroidThresholdsForRegularMarksAndTheses() {
        val sample = SampleAgendaRepository.buildDefaultSampleSnapshots().values.first().recentMarks.first()
        for ((score, expected) in listOf(
            4.99 to GradeBand.LOW, 5.0 to GradeBand.OK, 6.99 to GradeBand.OK,
            7.0 to GradeBand.GOOD, 8.99 to GradeBand.GOOD, 9.0 to GradeBand.TOP, 10.0 to GradeBand.TOP,
        )) {
            for (thesis in listOf(false, true)) {
                val mark = sample.copy(subject = "Matematica", value = MarkValue.Numeric(score), isThesis = thesis)
                val badge = GradeBadge(mark, AppStringCatalog.ro)
                check(badge.band == expected && badge.thesis == thesis)
            }
        }
    }

    @PreviewTestCase
    fun homePreviewsTomorrowOnlyAfterLessonsOrOnConfirmedFreeDays() {
        val samples = SampleAgendaRepository.buildDefaultSampleSnapshots()
        for (source in samples.values) {
            val date = source.referenceIsoDate
            val tomorrow = "2026-10-28"
            val original = PreviewStudent(source, AppStringCatalog.en)
            check(original.average == null)
            check(PreviewAgenda("en").students.single { it.studentKey == original.studentKey }.average != null)
            val current = original.day(0)
            check(current.tomorrow == null)
            check(current.rows.first().progress == 1.0)
            check(current.focus!!.progress in 0.4..0.5)
            check(current.rows.single { it.next }.progress == 0.0)
            val finished = PreviewStudent(source.copy(referenceTimeHm = "22:00"), AppStringCatalog.en).day(0)
            check(finished.tomorrow!!.rows.map { it.title } == source.weekLessonsByDay[2]!!.map { it.subject })
            val free = source.copy(lessonsByDate = mapOf(date to emptyList()))
            val preview = PreviewStudent(free, AppStringCatalog.en).day(0)
            check(preview.rows.isEmpty() && preview.tomorrow!!.rows.isNotEmpty())
            val bothFree = free.copy(lessonsByDate = mapOf(date to emptyList(), tomorrow to emptyList()))
            val next = checkNotNull(PreviewStudent(bothFree, AppStringCatalog.en).day(0).tomorrow)
            check(next.rows.isEmpty() && !next.unavailable)
            val missing = free.copy(weekLessonsByDay = emptyMap(), todayLessons = emptyList())
            check(PreviewStudent(missing, AppStringCatalog.en).day(0).tomorrow!!.unavailable)
            val unknown = missing.copy(lessonsByDate = emptyMap())
            val unavailable = PreviewStudent(unknown, AppStringCatalog.en).day(0)
            check(unavailable.unavailable && unavailable.tomorrow == null)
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
