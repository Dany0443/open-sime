package md.sime.opensime

import androidx.compose.runtime.*
import androidx.compose.ui.window.ComposeUIViewController
import md.sime.opensime.core.data.SampleAgendaRepository
import md.sime.opensime.core.designsystem.OpenSimeSettingsState
import md.sime.opensime.core.designsystem.OpenSimeTheme
import md.sime.opensime.core.designsystem.PageEntranceScope
import md.sime.opensime.core.i18n.AppLanguage
import md.sime.opensime.core.model.StudentId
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
    var settings by remember { mutableStateOf(initialSettings(language)) }
    var showSettings by remember { mutableStateOf(false) }
    var destination by remember { mutableStateOf(HOME) }
    var profile by remember { mutableStateOf(false) }
    var detail by remember(selected) { mutableStateOf<SubjectDetailsKey?>(null) }
    fun select(page: TopLevelDestination) {
        destination = page
        profile = false
    }

    OpenSimeTheme(settings) {
        OpenSimeAdaptiveShell(
            currentDestination = destination,
            isProfileSelected = profile,
            onSelectDestination = ::select,
            onSelectProfile = { profile = true },
            onOpenSettings = { showSettings = true },
            availableStudents = snapshots.values.map { it.student },
            selectedStudentId = selected,
            onSelectStudent = { if (it in snapshots) selected = it },
            simpleMode = settings.simpleMode,
            isSamplePreview = true,
        ) {
            key(selected, profile, destination) {
                PageEntranceScope(selected.value, settings.reduceMotion) {
                    if (profile) ProfileScreen(snapshot)
                    else when (destination) {
                        HOME -> HomeScreen(
                            snapshot, { select(MARKS) }, { select(TIMETABLE) },
                            { select(ABSENCES) }, { select(HOMEWORK) }, settings.simpleMode,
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
        if (showSettings) SettingsDialog(settings, { settings = it }, { showSettings = false })
    }
}
