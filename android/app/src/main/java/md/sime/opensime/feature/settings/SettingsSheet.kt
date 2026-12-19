package md.sime.opensime.feature.settings

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.SizeTransform
import androidx.compose.animation.togetherWith
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.core.snap
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.LoadingIndicator
import androidx.compose.material3.FilledTonalButton
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Checkbox
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.TextButton
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.listSaver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import android.content.Intent
import android.net.Uri
import kotlinx.coroutines.launch
import md.sime.opensime.BuildConfig
import md.sime.opensime.core.update.GitHubUpdateChecker
import md.sime.opensime.core.update.UpdateResult
import md.sime.opensime.core.update.AndroidUpdate
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import md.sime.opensime.core.designsystem.LocalOpenSimeSemanticColors
import md.sime.opensime.core.designsystem.OpenSimeIcons
import md.sime.opensime.core.designsystem.OpenSimeSettingsState
import md.sime.opensime.core.designsystem.SegmentedOptionRow
import md.sime.opensime.core.designsystem.ThemeMode
import md.sime.opensime.core.i18n.AppLanguage
import md.sime.opensime.core.i18n.LocalAppStrings

/**
 * Port of `#settings-dialog` from `web/index.html` and `web/public/style.css:3230-3318`.
 * Contains language, theme and accessibility settings.
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun SettingsDialog(
    settings: OpenSimeSettingsState,
    onUpdateSettings: (OpenSimeSettingsState) -> Unit,
    onDismiss: () -> Unit,
    isLoggedIn: Boolean = false,
    onLogout: (() -> Unit)? = null,
    checkUpdates: suspend () -> UpdateResult = {
        GitHubUpdateChecker.check(BuildConfig.VERSION_NAME.removeSuffix("-debug"))
    },
) {
    val strings = LocalAppStrings.current
    val colorScheme = MaterialTheme.colorScheme
    val highContrast = LocalOpenSimeSemanticColors.current.highContrast
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var checking by remember { mutableStateOf(false) }
    var result by rememberSaveable(stateSaver = updateResultSaver) { mutableStateOf<UpdateResult>(UpdateResult.Idle) }
    val labels = strings.updateLabels

    Dialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(usePlatformDefaultWidth = false),
    ) {
        Surface(
            shape = MaterialTheme.shapes.extraLarge,
            color = colorScheme.surfaceContainerHigh,
            contentColor = colorScheme.onSurface,
            border = BorderStroke(
                width = if (highContrast) 2.dp else 1.dp,
                color = if (highContrast) colorScheme.onSurface else colorScheme.outlineVariant,
            ),
            modifier = Modifier
                .padding(horizontal = 16.dp, vertical = 24.dp)
                .widthIn(max = 520.dp)
                .fillMaxWidth()
                .testTag("settings_dialog"),
        ) {
            Column(modifier = Modifier.fillMaxWidth()) {
                // `.settings-dialog-header`
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 20.dp, vertical = 12.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = strings.settingsTitle,
                        style = MaterialTheme.typography.titleLargeEmphasized,
                        color = colorScheme.onSurface,
                    )
                    IconButton(
                        onClick = onDismiss,
                        modifier = Modifier
                            .sizeIn(minWidth = 48.dp, minHeight = 48.dp)
                            .testTag("settings_close_btn"),
                    ) {
                        Icon(
                            imageVector = OpenSimeIcons.Close,
                            contentDescription = strings.actionClose,
                            tint = colorScheme.onSurfaceVariant,
                        )
                    }
                }

                HorizontalDivider(color = colorScheme.outlineVariant)

                // `.settings-dialog-body`
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .weight(1f, fill = false)
                        .verticalScroll(rememberScrollState())
                        .padding(20.dp),
                    verticalArrangement = Arrangement.spacedBy(20.dp),
                ) {
                    SettingsSection(title = labels[0]) {
                        Text("${labels[6]}: ${BuildConfig.VERSION_NAME}")
                        val buttonLabel = when {
                            checking -> labels[2]
                            result == UpdateResult.UpToDate -> strings.updateLatestInstalled
                            result == UpdateResult.NoUpdate -> labels[3]
                            result == UpdateResult.Unavailable -> labels[4]
                            result is UpdateResult.Available -> labels[5]
                            else -> labels[1]
                        }
                        val effects = if (settings.reduceMotion) snap<Float>() else MaterialTheme.motionScheme.defaultEffectsSpec<Float>()
                        FilledTonalButton(onClick = check@{
                            if (checking) return@check
                            result = UpdateResult.Idle
                            checking = true
                            scope.launch {
                                try { result = checkUpdates() }
                                finally { checking = false }
                            }
                        }, enabled = !checking, modifier = Modifier.fillMaxWidth().sizeIn(minHeight = 56.dp)
                            .testTag("settings_check_updates")
                            .semantics { liveRegion = LiveRegionMode.Polite }) {
                            AnimatedContent(targetState = buttonLabel,
                                transitionSpec = {
                                    (fadeIn(effects) togetherWith fadeOut(effects))
                                        .using(SizeTransform(clip = true, sizeAnimationSpec = { _, _ -> snap() }))
                                }, label = "update_button_content") { label ->
                                Row(horizontalArrangement = Arrangement.spacedBy(10.dp),
                                    verticalAlignment = Alignment.CenterVertically) {
                                    if (label == labels[2] && !settings.reduceMotion) LoadingIndicator(Modifier.size(24.dp))
                                    else if (label == strings.updateLatestInstalled) Icon(OpenSimeIcons.CheckCircle,
                                        contentDescription = null, modifier = Modifier.size(24.dp))
                                    Text(label, modifier = Modifier.weight(1f, fill = false), textAlign = TextAlign.Center)
                                }
                            }
                        }
                    }

                    // Section 1: Language (`Limbă`)
                    SettingsSection(title = strings.settingsLangTitle) {
                        SegmentedOptionRow(
                            options = AppLanguage.entries.map { it to it.nativeLabel },
                            selectedOption = settings.language,
                            onSelectOption = { onUpdateSettings(settings.copy(language = it)) },
                            testTagPrefix = "setting_lang",
                        )
                    }

                    // Section 2: Theme (`Temă` - Light and Dark only)
                    SettingsSection(title = strings.settingsThemeTitle) {
                        SegmentedOptionRow(
                            options = listOf(
                                ThemeMode.LIGHT to strings.settingsThemeLight,
                                ThemeMode.DARK to strings.settingsThemeDark,
                            ),
                            selectedOption = if (settings.themeMode == ThemeMode.DARK) ThemeMode.DARK else ThemeMode.LIGHT,
                            onSelectOption = { onUpdateSettings(settings.copy(themeMode = it)) },
                            testTagPrefix = "setting_theme",
                        )
                    }

                    // Section 3: Accessibility options (`Opțiuni accesibilitate`)
                    SettingsSection(title = strings.settingsA11yTitle) {
                        Column {
                            SettingToggleRow(
                                title = strings.simpleModeTitle,
                                description = strings.simpleModeDesc,
                                checked = settings.simpleMode,
                                onCheckedChange = { onUpdateSettings(settings.copy(simpleMode = it)) },
                                testTag = "setting_simple_mode",
                            )
                            HorizontalDivider(color = colorScheme.surfaceContainerHighest)
                            SettingToggleRow(
                                title = strings.contrastTitle,
                                description = strings.contrastDesc,
                                checked = settings.highContrast,
                                onCheckedChange = { onUpdateSettings(settings.copy(highContrast = it)) },
                                testTag = "setting_contrast",
                            )
                            HorizontalDivider(color = colorScheme.surfaceContainerHighest)
                            SettingToggleRow(
                                title = strings.reduceMotionTitle,
                                description = strings.reduceMotionDesc,
                                checked = settings.reduceMotion,
                                onCheckedChange = { onUpdateSettings(settings.copy(reduceMotion = it)) },
                                testTag = "setting_reduce_motion",
                            )
                        }
                    }

                }
                if (isLoggedIn && onLogout != null) {
                    HorizontalDivider(color = colorScheme.outlineVariant)
                    OutlinedButton(
                        onClick = onLogout,
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 20.dp, vertical = 12.dp)
                            .sizeIn(minHeight = 48.dp)
                            .testTag("settings_action_logout"),
                    ) {
                        Icon(
                            imageVector = OpenSimeIcons.Logout,
                            contentDescription = null,
                            modifier = Modifier
                                .padding(end = 8.dp)
                                .size(18.dp),
                        )
                        Text(strings.logoutAction)
                    }
                }
            }
        }
    }
    val update = (result as? UpdateResult.Available)?.update
    if (update != null) {
        UpdateDialog(
            update = update,
            onDismiss = { result = UpdateResult.Idle },
            onViewRelease = {
                context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(update.releaseUrl)))
                result = UpdateResult.Idle
            },
        )
    }
}

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun UpdateDialog(update: AndroidUpdate, onDismiss: () -> Unit, onViewRelease: () -> Unit) {
    val strings = LocalAppStrings.current
    val labels = strings.updateLabels
    val colors = MaterialTheme.colorScheme
    val type = MaterialTheme.typography
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(labels[5], style = type.headlineSmallEmphasized) },
        text = {
            Column(
                modifier = Modifier.fillMaxWidth().verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(16.dp),
            ) {
                Surface(shape = MaterialTheme.shapes.large, color = colors.surfaceContainerHighest) {
                    val installed = BuildConfig.VERSION_NAME.removeSuffix("-debug")
                    if (LocalDensity.current.fontScale >= 1.35f) {
                        Column(Modifier.padding(4.dp)) {
                            VersionLabel(labels[6], installed, Modifier.fillMaxWidth())
                            VersionLabel(labels[7], update.version, Modifier.fillMaxWidth(), highlight = true)
                        }
                    } else {
                        Row(Modifier.padding(4.dp), verticalAlignment = Alignment.CenterVertically) {
                            VersionLabel(labels[6], installed, Modifier.weight(1f))
                            Icon(OpenSimeIcons.ChevronRight, contentDescription = null, tint = colors.primary)
                            VersionLabel(labels[7], update.version, Modifier.weight(1f), highlight = true)
                        }
                    }
                }
                if (update.notes.isNotBlank()) {
                    Text(strings.updateWhatsNew, style = type.titleMediumEmphasized, color = colors.onSurface)
                    update.notes.lines().forEach { note ->
                        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                            Text("•", color = colors.primary, style = type.bodyLarge, modifier = Modifier.alignByBaseline())
                            Text(note, style = type.bodyMedium, modifier = Modifier.alignByBaseline())
                        }
                    }
                }
            }
        },
        confirmButton = {
            Button(onClick = onViewRelease, modifier = Modifier.sizeIn(minHeight = 48.dp)) { Text(labels[8]) }
        },
        dismissButton = {
            TextButton(onClick = onDismiss, modifier = Modifier.sizeIn(minHeight = 48.dp)) { Text(labels[9]) }
        },
    )
}

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
private fun VersionLabel(label: String, version: String, modifier: Modifier, highlight: Boolean = false) {
    val colors = MaterialTheme.colorScheme
    val type = MaterialTheme.typography
    Surface(
        modifier = modifier.semantics(mergeDescendants = true) {},
        shape = MaterialTheme.shapes.medium,
        color = if (highlight) colors.primaryContainer else colors.surfaceContainerHighest,
    ) {
        Column(Modifier.padding(8.dp), horizontalAlignment = Alignment.CenterHorizontally) {
            Text(label, style = type.labelMedium, textAlign = TextAlign.Center)
            Text(version, style = if (highlight) type.titleLargeEmphasized else type.titleLarge)
        }
    }
}

private val updateResultSaver = listSaver<UpdateResult, String>(
    save = { result ->
        when (result) {
            is UpdateResult.Available -> listOf("available", result.update.version, result.update.releaseUrl, result.update.notes)
            UpdateResult.UpToDate -> listOf("current")
            UpdateResult.NoUpdate -> listOf("none")
            UpdateResult.Unavailable -> listOf("unavailable")
            UpdateResult.Idle -> listOf("idle")
        }
    },
    restore = { saved ->
        when (saved.firstOrNull()) {
            "available" -> if (saved.size == 4) UpdateResult.Available(AndroidUpdate(saved[1], saved[2], saved[3])) else null
            "current" -> UpdateResult.UpToDate
            "none" -> UpdateResult.NoUpdate
            "unavailable" -> UpdateResult.Unavailable
            "idle" -> UpdateResult.Idle
            else -> null
        }
    },
)

@Composable
private fun SettingsSection(
    title: String,
    content: @Composable () -> Unit,
) {
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Text(
            text = title.uppercase(),
            style = MaterialTheme.typography.labelLarge.copy(
                fontWeight = FontWeight.Bold,
                letterSpacing = 0.6.sp,
            ),
            color = MaterialTheme.colorScheme.primary,
        )
        content()
    }
}

@Composable
private fun SettingToggleRow(
    title: String,
    description: String,
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
    testTag: String,
) {
    val colorScheme = MaterialTheme.colorScheme
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(12.dp))
            .clickable(
                role = Role.Checkbox,
                onClick = { onCheckedChange(!checked) },
            )
            .padding(vertical = 10.dp, horizontal = 4.dp)
            .testTag(testTag),
        verticalAlignment = Alignment.Top,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Checkbox(
            checked = checked,
            onCheckedChange = null,
            modifier = Modifier.padding(top = 2.dp),
        )
        Column(
            modifier = Modifier.weight(1f),
            verticalArrangement = Arrangement.spacedBy(2.dp),
        ) {
            Text(
                text = title,
                style = MaterialTheme.typography.bodyLarge.copy(
                    fontWeight = FontWeight.Bold,
                ),
                color = colorScheme.onSurface,
            )
            Text(
                text = description,
                style = MaterialTheme.typography.bodySmall,
                color = colorScheme.onSurfaceVariant,
            )
        }
    }
}
