package md.sime.opensime.core.portal

import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import md.sime.opensime.PreviewStudent
import md.sime.opensime.core.i18n.AppLanguage
import md.sime.opensime.core.i18n.AppStringCatalog
import md.sime.opensime.core.i18n.AppStrings
import md.sime.opensime.core.i18n.errorMessageFor
import md.sime.opensime.core.model.StudentId

class StudentChoice internal constructor(val key: String, val name: String)

class NativePage internal constructor(page: Dashboard, labels: AppStrings) {
    val student = PreviewStudent(page.snapshot, labels)
    val selected = page.selected.value
    val choices = page.students.map { StudentChoice(it.id.value, it.fullName) }
}

class NativeResult internal constructor(val page: NativePage?, val message: String? = null)

/** One APEX session has one active child. Serialize even across network suspensions. */
class NativeSession(private val services: AppleServices) {
    private val portal = ApplePortal(services)
    private val worker = CoroutineScope(Dispatchers.Default)
    private val mutex = Mutex()
    private var current: Dashboard? = null
    private var rendered: NativePage? = null

    fun strings(language: String): AppStrings = AppStringCatalog.forLanguage(
        AppLanguage.entries.firstOrNull { it.code == language } ?: AppLanguage.RO,
    )

    fun restore(language: String, completion: (NativeResult) -> Unit) =
        run(language, completion) {
            services.loadAccount()?.let { portal.login(it, remember = true, restoring = true) }
        }

    fun login(account: StoredAccount, remember: Boolean, language: String, completion: (NativeResult) -> Unit) =
        run(language, completion) { portal.login(account, remember) }

    fun select(key: String, language: String, completion: (NativeResult) -> Unit) =
        run(language, completion) { portal.switch(StudentId(key)) }

    fun relabel(language: String, completion: (NativeResult) -> Unit) =
        run(language, completion) { current }

    fun logout(language: String, completion: (NativeResult) -> Unit) =
        run(language, completion, signingOut = true) {
            current = null
            rendered = null
            portal.logout()
            null
        }

    private fun run(
        language: String,
        completion: (NativeResult) -> Unit,
        signingOut: Boolean = false,
        operation: suspend () -> Dashboard?,
    ) {
        worker.launch {
            val result = mutex.withLock {
                val labels = strings(language)
                try {
                    val page = operation()
                    val next = page?.let { NativePage(it, labels) }
                    current = page
                    rendered = next
                    NativeResult(next)
                } catch (error: Exception) {
                    if (error is SimeSessionExpiredError || error is SimeStudentMismatchError) {
                        current = null
                        rendered = null
                        services.resetSession()
                    }
                    NativeResult(rendered, if (signingOut) labels.logoutCleanupFailed else labels.errorMessageFor(error))
                }
            }
            completion(result)
        }
    }
}
