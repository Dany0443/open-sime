package md.sime.opensime.core.portal

import md.sime.opensime.core.model.StudentAgendaSnapshot
import md.sime.opensime.core.model.StudentId
import md.sime.opensime.core.model.StudentProfile
import kotlin.coroutines.resume
import kotlin.coroutines.suspendCoroutine
import kotlin.time.Clock

// These are the only portal operations that cross the Swift boundary.
class StoredAccount(val username: String, val password: String, val student: Boolean)

interface PortalResult {
    fun finish(status: Int, body: String?)
}

interface AppleServices {
    fun loadAccount(): StoredAccount?
    fun saveAccount(account: StoredAccount): Boolean
    fun clearAccount(): Boolean
    fun resetSession()
    fun request(url: String, form: String?, referer: String?, result: PortalResult)
}

internal class StorageFailure : Exception()

internal class Dashboard(
    val snapshot: StudentAgendaSnapshot,
    val selected: StudentId,
    val students: List<StudentProfile>,
)

internal class ApplePortal(private val services: AppleServices) {
    private var revision = 0L
    private var studentOnly = true
    private var sessionId = ""
    private var targets = emptyMap<StudentId, String>()
    private var blockedUntil = 0L

    fun logout() {
        reset()
        if (!services.clearAccount()) throw StorageFailure()
    }

    private fun reset() {
        revision++
        targets = emptyMap()
        sessionId = ""
        services.resetSession()
    }

    private fun checkRateLimit() {
        if (Clock.System.now().epochSeconds < blockedUntil) throw SimeRateLimitError("Wait before retrying")
    }

    suspend fun login(account: StoredAccount, remember: Boolean, restoring: Boolean = false): Dashboard {
        checkRateLimit()
        val username = account.username.trim()
        if (username.isBlank() || username.length > 128 || account.password.length !in 1..256) {
            throw SimeLoginRejectedError("Invalid input")
        }
        reset()
        if (!restoring && !services.clearAccount()) throw StorageFailure()
        val operation = revision
        studentOnly = account.student
        val role = if (studentOnly) "2" else "1"
        try {
            val entry = request(SimeUrlValidator.PUBLIC_PORTAL_URL)
            val dialog = SimeLoginParser.findDialogUrl(entry, role)
            val tokens = SimeLoginParser.parseLoginDialogTokens(request(dialog))
            val action = tokens.actionUrl.substringBefore('?')
            if (action !in setOf("https://agenda.sime.md/ords/wwv_flow.accept", "https://agenda.sime.md/ords/wwv_flow.ajax")) {
                throw SimeParseError("Unexpected login action")
            }
            val payload = buildLoginPayloadJson(
                tokens.pSalt, tokens.pPageItemsProtected, role, tokens.checksums["P101_USER_TYPE"],
                if (studentOnly) "Autentificare elev" else "Autentificare părinte",
                tokens.checksums["P101_USER_TYPE_NAME"], username, account.password,
            )
            val form = mapOf(
                "p_flow_id" to tokens.pFlowId, "p_flow_step_id" to tokens.pFlowStepId,
                "p_instance" to tokens.pInstance, "p_page_submission_id" to tokens.pPageSubmissionId,
                "p_request" to "LOGIN", "p_reload_on_submit" to tokens.pReloadOnSubmit, "p_json" to payload,
            ).entries.joinToString("&") { (key, value) -> "$key=" + SimeUrlValidator.encodeUriComponent(value) }
            val redirect = SimeLoginParser.parseLoginResponseRedirect(request(tokens.actionUrl, form, dialog))
            sessionId = redirect.sessionId
            val page = dashboard(request(redirect.portalUrl), redirect.portalUrl, expected = null)
            if (remember && !restoring && !services.saveAccount(account)) throw StorageFailure()
            return page
        } catch (failure: Exception) {
            if (operation == revision) {
                reset()
                if (failure is SimeRateLimitError) blockedUntil = Clock.System.now().epochSeconds + failure.waitSeconds
                if (restoring && failure is SimeLoginRejectedError && !services.clearAccount()) throw StorageFailure()
            }
            throw failure
        }
    }

    suspend fun switch(student: StudentId): Dashboard {
        checkRateLimit()
        val href = targets[student] ?: throw SimeStudentMismatchError()
        revision++
        val updated = Regex("""(f\?p=[^:]+:[^:]+:)[^:]*|([?&;:]session=)\d+""", RegexOption.IGNORE_CASE)
            .replace(href) { it.groupValues[1] + it.groupValues[2] + sessionId }
        return dashboard(request(updated), updated, student)
    }

    private suspend fun request(url: String, form: String? = null, referer: String? = null): String {
        val operation = revision
        val (status, body) = suspendCoroutine { continuation ->
            services.request(SimeUrlValidator.resolveSimeUrl(url), form, referer, object : PortalResult {
                override fun finish(status: Int, body: String?) = continuation.resume(status to body)
            })
        }
        if (revision != operation) throw SimeSessionExpiredError("Session changed")
        if (status == 429 || status == 503) {
            blockedUntil = Clock.System.now().epochSeconds + SimePortalError.DEFAULT_WAIT_SECONDS
            throw SimeRateLimitError("Wait before retrying")
        }
        if (status !in 200..299 || body == null) throw SimeNetworkError("Portal unavailable")
        return body
    }

    private suspend fun dashboard(html: String, url: String, expected: StudentId?): Dashboard {
        val doc = SimePortalParser.parseHtml(html)
        if (!SimePortalParser.isDashboard(doc)) throw SimeSessionExpiredError("Dashboard missing")
        val identity = SimeStudentParser.parseStudentProfile(doc)
        if (identity.id.isBlank() || identity.fullName.isBlank()) throw SimeStudentMismatchError()
        val canonical = StudentId(identity.id)
        val links = SimeStudentParser.parseStudentLinks(doc)
        val current = links.filter { it.isCurrent }
        if (current.size > 1) throw SimeStudentMismatchError()
        val active = current.singleOrNull()
        if (active != null && SimeStudentParser.normalizeName(active.name) != SimeStudentParser.normalizeName(identity.fullName)) {
            throw SimeStudentMismatchError()
        }
        // The portal uses a distinct switch-link ID and page ID for the same child.
        val selected = active?.studentId?.takeIf { it.isNotBlank() }?.let(::StudentId) ?: canonical
        if (expected != null && selected != expected) throw SimeStudentMismatchError()
        val student = SimeDomHelpers.getInputValue(doc, SimeUrlValidator.ITEM_STUDENT_ID)
        if (student != canonical.value) throw SimeStudentMismatchError()
        val checksum = SimeDomHelpers.getItemChecksum(doc, SimeUrlValidator.ITEM_STUDENT_ID)
        val salt = SimeDomHelpers.getInputValue(doc, "pSalt")
        val flow = SimeLoginParser.extractPageFlowInfo(doc)
        suspend fun ajax(plugin: String, extra: Map<String, String> = emptyMap()): String {
            if (checksum.isNullOrBlank() || salt.isBlank() || sessionId.isBlank()) {
                throw SimeParseError("Missing dashboard tokens")
            }
            val payload = buildAjaxPayloadJson(
                salt, SimeDomHelpers.getInputValue(doc, "pPageItemsProtected"), student, checksum,
            )
            val fields = mapOf(
                "p_flow_id" to flow.flowId, "p_flow_step_id" to flow.flowStepId,
                "p_instance" to sessionId, "p_request" to "PLUGIN=$plugin", "p_json" to payload,
            ) + extra
            val form = fields.entries.joinToString("&") { (key, value) ->
                "$key=" + SimeUrlValidator.encodeUriComponent(value)
            }
            return request("https://agenda.sime.md/ords/wwv_flow.ajax?p_context=main/main-page/$sessionId", form, url)
        }

        val reports = mutableListOf<SemesterReportInput>()
        for (region in SimePortalParser.REGIONS) {
            val scope = SimePortalParser.findSemesterScope(doc, region)
            if (scope != null && SimePortalParser.parseSemesterReportFromRoot(scope).isNotEmpty()) continue
            val plugin = SimePortalParser.findReportAjaxId(html, region.id) ?: continue
            val report = SimePortalParser.parseSemesterReport(ajax(plugin))
            if (report.isNotEmpty()) reports.add(SemesterReportInput(semester = region.semester, report = report))
        }
        val today = ChisinauTime.todayChisinau()
        val monday = ChisinauTime.weekStart(today)
        val calendar = SimePortalParser.findCalendarAjaxId(html)?.let { plugin ->
            fun date(offset: Int) = ChisinauTime.addDays(monday, offset).replace("-", "")
            val body = ajax(plugin, mapOf(
                "x01" to "GET", "x02" to date(-7) + "000000", "x03" to date(13) + "235959",
            ))
            val raw = SimpleJson.parse(body) as? List<*> ?: throw SimeParseError("Invalid calendar")
            val events = SimePortalParser.parseCalendarEvents(body)
            if (events.size != raw.size) throw SimeParseError("Incomplete calendar")
            events
        }
        val parsed = SimePortalParser.parseFullPortal(html, today, reports, calendar.orEmpty())
        val page = if (calendar == null) parsed else {
            val days = SimeCalendarAndTeachersParser.groupByDay(calendar).toMutableMap()
            for (offset in -7..13) days.getOrPut(ChisinauTime.addDays(monday, offset)) { emptyList() }
            val schedule = ParsedSchedule(monday, days)
            parsed.copy(schedule = schedule, orar = schedule, timetable = days[today].orEmpty())
        }
        val now = Clock.System.now().toEpochMilliseconds()
        val sync = buildMap {
            put("grades", now)
            if (calendar != null) put("timetable", now)
        }
        val snapshot = SimePortalParser.toStudentAgendaSnapshot(page, today, ChisinauTime.chisinauHm(now), canonical)
            .verifyStudentOwnership(canonical).copy(successfulSyncMillis = sync)
        val profiles = linkedMapOf(selected to snapshot.student.copy(id = selected))
        val verified = mutableMapOf<StudentId, String>()
        for (link in links) {
            if (link.studentId.isBlank() || link.name.isBlank()) continue
            val key = StudentId(link.studentId)
            if (studentOnly && key != selected) continue
            if (!Regex("""[?&](cs|checksum)=[^&#]+""", RegexOption.IGNORE_CASE).containsMatchIn(link.href)) continue
            if (key in verified) throw SimeStudentMismatchError()
            verified[key] = SimeUrlValidator.resolveSimeUrl(link.href)
            // Unselected children have no verified profile data beyond their link.
            if (key != selected) profiles[key] = StudentProfile(key, link.name, "", "", "", 0, "")
        }
        targets = verified
        return Dashboard(snapshot, selected, profiles.values.toList())
    }
}
