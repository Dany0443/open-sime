package md.sime.opensime.core.portal

import md.sime.opensime.PreviewTestCase
import md.sime.opensime.core.model.StudentId

class PortalFixtureTest {
    @PreviewTestCase
    fun calendarAndReportPreserveThesesAndQualifiers() {
        val report = SimePortalParser.parseSemesterReport(fixture("report_sem1_marks_theses_qualifiers"))
        check(report.size == 3)
        val marks = report.getValue("Fizica").marks
        check(marks.map { it.value } == listOf(8.0, 10.0, 9.0))
        check(marks.single { it.isThesis }.date == "2026-11-15")
        val music = report.getValue("Educație muzicală").marks
        check(music.size == 2 && music.all { it.kind == "qualifier" && it.value == null })
        val entries = SimePortalParser.parseCalendarEvents(fixture("calendar_events_week_sanitized"))
        check(entries.size == 3 && entries.first().subject == "Chimia" && !entries.first().isAbsence)
        check(ChisinauTime.chisinauHm(entries.first().start) == "08:00")
    }

    @PreviewTestCase
    fun recognizesBothRolesAndRequiresCompleteDialog() {
        val entry = fixture("public_entry_parent_and_student")
        for (role in listOf("1", "2")) {
            check(SimeLoginParser.findDialogUrl(entry, role).contains("p101_user_type=$role"))
        }
        check(SimeLoginParser.parseLoginDialogTokens(fixture("login_dialog_valid")).actionUrl ==
            "https://agenda.sime.md/ords/wwv_flow.accept")
        check(runCatching {
            SimeLoginParser.parseLoginDialogTokens(fixture("login_dialog_incomplete_missing_salt"))
        }.exceptionOrNull() is SimeParseError)
    }

    @PreviewTestCase
    fun rejectsUntrustedRedirectsAndDistinguishesRateLimits() {
        fun redirect(name: String) = SimeLoginParser.parseLoginResponseRedirect(fixture("login_response_$name"))
        check(redirect("success").portalUrl.startsWith("https://agenda.sime.md/ords/"))
        check(runCatching { redirect("rejected") }.exceptionOrNull() is SimeLoginRejectedError)
        check(runCatching { redirect("throttled") }.exceptionOrNull() is SimeRateLimitError)
        check(runCatching { redirect("untrusted_redirect") }.isFailure)
        for (url in listOf("http://agenda.sime.md/ords/", "//example.org/ords/",
            "https://agenda.sime.md@example.org/ords/", "https://agenda.sime.md:444/ords/")) {
            check(runCatching { SimeUrlValidator.resolveSimeUrl(url) }.isFailure)
        }
    }

    @PreviewTestCase
    fun verifiesEachDashboardAgainstTheRequestedStudent() {
        val a = StudentId("ID_101")
        val b = StudentId("ID_201")
        fun read(key: String, expected: StudentId) = SimePortalParser.toStudentAgendaSnapshot(
            SimePortalParser.parseFullPortal(fixture("dashboard_student_${key}_sanitized"), "2026-10-26"),
            "2026-10-26", "08:55", expected,
        )
        check(read("a", a).student.className == "10A")
        check(read("b", b).student.className == "7B")
        check(runCatching { read("a", b) }.exceptionOrNull() is SimeStudentMismatchError)
        check(runCatching { read("b", a) }.exceptionOrNull() is SimeStudentMismatchError)
    }
}
