package md.sime.opensime.core.portal

import md.sime.opensime.PreviewStudent
import md.sime.opensime.PreviewTestCase
import md.sime.opensime.core.i18n.AppStringCatalog
import md.sime.opensime.core.model.GradeBand
import md.sime.opensime.core.model.StudentId
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import kotlin.coroutines.Continuation
import kotlin.coroutines.EmptyCoroutineContext
import kotlin.coroutines.startCoroutine

class PortalFixtureTest {
    @PreviewTestCase
    fun personalDevelopmentDescriptorsRemainVisibleWithoutAnAverage() {
        val dashboard = fixture("dashboard_student_a_sanitized")
            .replace("Matematica", "DEZVOLTARE  PERSONALA")
        for (group in listOf("9B", "12A")) {
            val snapshot = SimePortalParser.toStudentAgendaSnapshot(
                SimePortalParser.parseFullPortal(dashboard.replace("10A", group), "2026-10-26"),
                "2026-10-26", "08:55", StudentId("ID_101"),
            )
            check(snapshot.resolveProvisionalGeneralAverage() == null)
            val labels = AppStringCatalog.ro
            val student = PreviewStudent(snapshot.copy(gradesCoverageComplete = true), labels)
            check(student.average == null)
            val subject = student.sections.single { it.title == labels.tabMarks }.rows.single()
            check(subject.subjectRows.none { it.title == labels.subjectAverageEstimate })
            check(subject.badges.map { it.value }.toSet() == setOf("10", "8"))
            check(subject.badges.all { it.band == GradeBand.NONE })
        }
    }

    private class OfflineServices : AppleServices {
        val nextPage = CompletableDeferred<PortalResult>()
        var requests = 0
        val ajaxStudents = mutableListOf<String>()
        var saved: StoredAccount? = null
        var delayed: PortalResult? = null
        var role = "1"
        var outcome = "success"
        override fun loadAccount() = saved
        override fun saveAccount(account: StoredAccount): Boolean { saved = account; return true }
        override fun clearAccount(): Boolean { saved = null; return true }
        override fun resetSession() {}
        override fun request(url: String, form: String?, referer: String?, result: PortalResult) {
            if (form?.contains("p_request=PLUGIN") == true) {
                check(url.startsWith("https://agenda.sime.md/ords/wwv_flow.ajax?"))
                val decoded = SimeUrlValidator.safeUnquote(form)
                val id = listOf("ID_101", "ID_201").single { it in decoded }
                ajaxStudents.add(id)
                val response = if ("x01=GET" in decoded) {
                    check("x02=" in decoded && "x03=" in decoded)
                    fixture("calendar_events_week_sanitized")
                } else fixture("report_sem1_marks_theses_qualifiers")
                result.finish(200, response)
                return
            }
            val response = when (++requests) {
                1 -> "public_entry_parent_and_student"
                2 -> {
                    check(url.contains("p101_user_type=$role"))
                    "login_dialog_valid"
                }
                3 -> {
                    check(url.endsWith("/ords/wwv_flow.accept") && referer != null)
                    check(form != null && form.contains("p_request=LOGIN"))
                    "login_response_$outcome"
                }
                4 -> "dashboard_student_a_sanitized"
                else -> { delayed = result; nextPage.complete(result); return }
            }
            result.finish(200, fixture(response))
        }
    }

    @PreviewTestCase
    fun nativeWorkerPublishesOnlyVerifiedSnapshotsAndRelabelsWithoutNetwork() = runBlocking {
        withTimeout(20_000) {
            val services = OfflineServices()
            val worker = NativeSession(services)
            val first = CompletableDeferred<NativeResult>()
            worker.login(StoredAccount("fixture", "fixture", false), false, "en") { first.complete(it) }
            val initial = checkNotNull(first.await().page)
            check(initial.student.classLabel == "10A")
            val other = initial.choices.single { it.key != initial.selected }
            val second = CompletableDeferred<NativeResult>()
            worker.select(other.key, "en") { second.complete(it) }
            services.nextPage.await().finish(200, fixture("dashboard_student_b_sanitized"))
            val switched = checkNotNull(second.await().page)
            check(switched.student.classLabel == "7B" && switched.selected == other.key)
            check(initial.student.studentKey != switched.student.studentKey)
            val requests = services.requests to services.ajaxStudents.size
            val localized = CompletableDeferred<NativeResult>()
            worker.relabel("ro") { localized.complete(it) }
            val current = checkNotNull(localized.await().page)
            check(current.student.sections[1].title == "Reușita")
            check(current.student.studentKey == switched.student.studentKey)
            check(requests == services.requests to services.ajaxStudents.size)
            val end = CompletableDeferred<NativeResult>()
            worker.logout("ro") { end.complete(it) }
            check(end.await().page == null)
        }
    }

    private fun <T> begin(block: suspend () -> T): () -> Result<T> {
        var outcome: Result<T>? = null
        block.startCoroutine(object : Continuation<T> {
            override val context = EmptyCoroutineContext
            override fun resumeWith(result: Result<T>) { outcome = result }
        })
        return { checkNotNull(outcome) }
    }

    @PreviewTestCase
    fun remembersOnlyAfterVerifiedLoginAndDropsLateStudentResponses() {
        val services = OfflineServices()
        val portal = ApplePortal(services)
        val account = StoredAccount("fixture", "fixture", false)
        val page = begin { portal.login(account, remember = true) }().getOrThrow()
        check(services.requests == 4 && services.saved === account)
        check(page.snapshot.student.className == "10A")
        check(services.ajaxStudents.size in 1..3 && services.ajaxStudents.all { it == "ID_101" })
        check(page.snapshot.successfulSyncMillis.containsKey("timetable"))
        val firstRequests = services.ajaxStudents.size
        val other = page.students.single { it.id != page.selected }
        val result = begin { portal.switch(other.id) }
        services.delayed!!.finish(200, fixture("dashboard_student_b_sanitized"))
        val second = result().getOrThrow()
        check(second.snapshot.student.className == "7B")
        val afterSwitch = services.ajaxStudents.drop(firstRequests)
        check(afterSwitch.size in 1..3 && afterSwitch.all { it == "ID_201" })
        val first = second.students.single { it.id != second.selected }
        val old = begin { portal.switch(first.id) }
        portal.logout()
        services.delayed!!.finish(200, fixture("dashboard_student_a_sanitized"))
        check(old().isFailure && services.saved == null)
        check(services.ajaxStudents.size == firstRequests + afterSwitch.size)
    }

    @PreviewTestCase
    fun rejectsSwappedPagesAndRestrictsStudentSessions() {
        val services = OfflineServices()
        val portal = ApplePortal(services)
        val page = begin { portal.login(StoredAccount("fixture", "fixture", false), false) }().getOrThrow()
        check(services.saved == null)
        val pending = begin { portal.switch(page.students.single { it.id != page.selected }.id) }
        services.delayed!!.finish(200, fixture("dashboard_student_a_sanitized"))
        check(pending().exceptionOrNull() is SimeStudentMismatchError)
        val student = OfflineServices().apply { role = "2" }
        val single = begin { ApplePortal(student).login(StoredAccount("fixture", "fixture", true), false) }().getOrThrow()
        check(single.students.single().id == single.selected)
    }

    @PreviewTestCase
    fun doesNotPersistOrContinueAfterBadCredentials() {
        val services = OfflineServices().apply { outcome = "rejected" }
        val result = begin { ApplePortal(services).login(StoredAccount("fixture", "fixture", false), true) }()
        check(result.exceptionOrNull() is SimeLoginRejectedError)
        check(services.saved == null && services.requests == 3)
    }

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
