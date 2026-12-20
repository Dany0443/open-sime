package md.sime.opensime

import androidx.compose.runtime.*
import androidx.compose.ui.window.ComposeUIViewController
import md.sime.opensime.core.data.SampleAgendaRepository
import md.sime.opensime.core.designsystem.OpenSimeSettingsState
import md.sime.opensime.core.designsystem.OpenSimeTheme
import md.sime.opensime.core.designsystem.PageEntranceScope
import md.sime.opensime.core.i18n.AppLanguage
import md.sime.opensime.core.model.StudentId
import md.sime.opensime.core.portal.Dashboard
import md.sime.opensime.feature.absences.AbsencesScreen
import md.sime.opensime.feature.home.HomeScreen
import md.sime.opensime.feature.homework.HomeworkScreen
import md.sime.opensime.feature.marks.MarksScreen
import md.sime.opensime.feature.profile.ProfileScreen
import md.sime.opensime.feature.settings.SettingsDialog
import md.sime.opensime.feature.subjects.SubjectDetailsKey
import md.sime.opensime.feature.subjects.subjectDetailsKeyForMark
import md.sime.opensime.feature.timetable.TimetableScreen
import md.sime.opensime.navigation.OpenSimeAdaptiveShell
import md.sime.opensime.navigation.TopLevelDestination
import md.sime.opensime.navigation.TopLevelDestination.*
import platform.UIKit.UIViewController

internal fun initialSettings(language: String) = OpenSimeSettingsState(
    language = AppLanguage.entries.singleOrNull { it.code == language } ?: AppLanguage.RO,
)

fun sampleController(language: String, studentKey: String): UIViewController = ComposeUIViewController {
    val snapshots = remember { SampleAgendaRepository.buildDefaultSampleSnapshots() }
    var selected by remember { mutableStateOf(StudentId(studentKey)) }
    val snapshot = snapshots.getValue(selected).verifyStudentOwnership(selected)
    val dashboard = Dashboard(snapshot, selected, snapshots.values.map { it.student })
    var settings by remember { mutableStateOf(initialSettings(language)) }
    var showSettings by remember { mutableStateOf(false) }
    OpenSimeTheme(settings) {
        Agenda(dashboard, settings, { showSettings = true }, { if (it in snapshots) selected = it })
        if (showSettings) SettingsDialog(settings, { settings = it }, { showSettings = false })
    }
}

@Composable
internal fun Agenda(
    page: Dashboard,
    settings: OpenSimeSettingsState,
    openSettings: () -> Unit,
    selectStudent: (StudentId) -> Unit,
    logout: (() -> Unit)? = null,
    refresh: () -> Unit = {},
) {
    val snapshot = page.snapshot
    val selected = page.selected
    var destination by remember { mutableStateOf(HOME) }
    var profile by remember { mutableStateOf(false) }
    var detail by remember(selected) { mutableStateOf<SubjectDetailsKey?>(null) }
    fun select(page: TopLevelDestination) {
        destination = page
        profile = false
    }

    OpenSimeAdaptiveShell(
        currentDestination = destination,
        isProfileSelected = profile,
        onSelectDestination = ::select,
        onSelectProfile = { profile = true },
        onOpenSettings = openSettings,
        availableStudents = page.students,
        selectedStudentId = selected,
        onSelectStudent = selectStudent,
        simpleMode = settings.simpleMode,
        isSamplePreview = logout == null,
        onSignOutClick = logout,
    ) {
        key(selected, profile, destination) {
            PageEntranceScope(selected.value, settings.reduceMotion) {
                if (profile) ProfileScreen(snapshot, onSignOutClick = logout)
                else when (destination) {
                    HOME -> HomeScreen(
                        snapshot, { select(MARKS) }, { select(TIMETABLE) },
                        { select(ABSENCES) }, { select(HOMEWORK) }, settings.simpleMode,
                        onRefresh = refresh,
                        reduceMotion = settings.reduceMotion,
                        onOpenGrade = {
                            detail = subjectDetailsKeyForMark(snapshot, it)
                            select(MARKS)
                        },
                    )
                    MARKS -> MarksScreen(snapshot, requestedSubject = detail, onSubjectRequestHandled = { detail = null })
                    TIMETABLE -> TimetableScreen(snapshot, settings.simpleMode)
                    ABSENCES -> AbsencesScreen(snapshot)
                    HOMEWORK -> HomeworkScreen(snapshot)
                }
            }
        }
    }
}
