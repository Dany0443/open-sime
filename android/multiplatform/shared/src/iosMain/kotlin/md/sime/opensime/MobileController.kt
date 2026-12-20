package md.sime.opensime

import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.window.ComposeUIViewController
import androidx.compose.ui.window.Dialog
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch
import md.sime.opensime.core.designsystem.OpenSimeSettingsState
import md.sime.opensime.core.designsystem.OpenSimeTheme
import md.sime.opensime.core.designsystem.ThemeMode
import md.sime.opensime.core.i18n.LocalAppStrings
import md.sime.opensime.core.i18n.errorMessageFor
import md.sime.opensime.core.model.AccountRole
import md.sime.opensime.core.model.StudentId
import md.sime.opensime.core.portal.*
import md.sime.opensime.feature.auth.LoginScreen
import md.sime.opensime.feature.auth.SignedOutScreen
import md.sime.opensime.feature.onboarding.OnboardingScreen
import md.sime.opensime.feature.settings.SettingsDialog
import platform.Foundation.NSUserDefaults
import platform.UIKit.UIViewController

private enum class Route { WELCOME, SIGNED_OUT, LOGIN }

private fun NSUserDefaults.readSettings(language: String) =
    initialSettings(stringForKey("language") ?: language).copy(
        themeMode = ThemeMode.entries.find { it.name == stringForKey("theme") } ?: ThemeMode.SYSTEM,
        highContrast = boolForKey("contrast"),
        simpleMode = boolForKey("simple"),
        reduceMotion = boolForKey("motion"),
        onboardingCompleted = boolForKey("onboarded"),
    )

private fun NSUserDefaults.saveSettings(settings: OpenSimeSettingsState) {
    setObject(settings.language.code, forKey = "language")
    setObject(settings.themeMode.name, forKey = "theme")
    setBool(settings.highContrast, forKey = "contrast")
    setBool(settings.simpleMode, forKey = "simple")
    setBool(settings.reduceMotion, forKey = "motion")
    setBool(settings.onboardingCompleted, forKey = "onboarded")
}

fun mobileController(language: String, services: AppleServices): UIViewController = ComposeUIViewController {
    val defaults = NSUserDefaults.standardUserDefaults
    val portal = remember { ApplePortal(services) }
    val scope = rememberCoroutineScope()
    var settings by remember { mutableStateOf(defaults.readSettings(language)) }
    var route by remember { mutableStateOf(if (settings.onboardingCompleted) Route.LOGIN else Route.WELCOME) }
    var page by remember { mutableStateOf<Dashboard?>(null) }
    var busy by remember { mutableStateOf(false) }
    var failure by remember { mutableStateOf<Throwable?>(null) }
    var showSettings by remember { mutableStateOf(false) }

    fun update(next: OpenSimeSettingsState) {
        defaults.saveSettings(next)
        settings = next
    }
    fun logout() {
        showSettings = false
        page = null
        route = Route.SIGNED_OUT
        defaults.setBool(true, forKey = "signedOut")
        failure = runCatching { portal.logout() }.exceptionOrNull()
    }
    fun load(block: suspend () -> Dashboard) {
        if (busy) return
        busy = true
        failure = null
        scope.launch {
            try {
                page = block()
                defaults.setBool(false, forKey = "signedOut")
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (error: Exception) {
                if (error is SimeSessionExpiredError || error is SimeStudentMismatchError) {
                    page = null
                    route = Route.LOGIN
                    services.resetSession()
                }
                failure = error
            } finally {
                busy = false
            }
        }
    }
    LaunchedEffect(Unit) {
        if (defaults.boolForKey("signedOut")) {
            route = Route.SIGNED_OUT
            if (!services.clearAccount()) failure = StorageFailure()
        } else if (settings.onboardingCompleted) {
            services.loadAccount()?.let { account ->
                load { portal.login(account, remember = true, restoring = true) }
            }
        }
    }

    OpenSimeTheme(settings) {
        val current = page
        val strings = LocalAppStrings.current
        val openSettings = { showSettings = true }
        if (current != null) {
            fun fetch(student: StudentId) = load { portal.switch(student) }
            Agenda(current, settings, openSettings, { if (it != current.selected) fetch(it) },
                logout = ::logout, refresh = { fetch(current.selected) })
            if (busy) Dialog(onDismissRequest = {}) { CircularProgressIndicator() }
        } else when (route) {
            Route.WELCOME -> OnboardingScreen(
                onContinueToSignIn = {
                    update(settings.copy(onboardingCompleted = true))
                    route = Route.LOGIN
                },
                onOpenSettings = openSettings,
                reduceMotion = settings.reduceMotion,
            )
            Route.SIGNED_OUT -> SignedOutScreen(
                onSignInClick = { route = Route.LOGIN },
                onOpenSettings = openSettings,
                onViewOnboarding = { route = Route.WELCOME },
            )
            Route.LOGIN -> LoginScreen(
                isAuthenticating = busy,
                authError = failure,
                onSignIn = { username, password, role, remember ->
                    load { portal.login(StoredAccount(username, password, role == AccountRole.STUDENT), remember) }
                },
                onBack = { failure = null; route = Route.SIGNED_OUT },
                onOpenSettings = openSettings,
                reduceMotion = settings.reduceMotion,
            )
        }
        if (showSettings) {
            SettingsDialog(settings, ::update, { showSettings = false }, current != null,
                if (current != null) ::logout else null)
        }
        if (current != null || route == Route.SIGNED_OUT) failure?.let { error ->
            AlertDialog(
                onDismissRequest = { failure = null },
                text = { Text(if (error is StorageFailure) strings.logoutCleanupFailed else strings.errorMessageFor(error)) },
                confirmButton = { TextButton(onClick = { failure = null }) { Text(strings.actionClose) } },
            )
        }
    }
}
