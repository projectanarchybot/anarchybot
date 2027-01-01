// The sections of the settings that hold what was there before, each with its cards: the devices, the
// providers of AI and the server (web/src/settings/sections).
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.assistant.AssistService
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.Look
import anarchy.app.ui.Say
import anarchy.app.ui.Switch
import anarchy.app.ui.Title
import anarchy.shared.contract.ServerSettings
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.pageWords
import anarchy.shared.state.TeamState
import android.Manifest
import android.app.KeyguardManager
import android.content.ComponentName
import android.content.Intent
import android.os.Build
import android.service.voice.VoiceInteractionService
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.lifecycle.compose.LifecycleResumeEffect
import android.provider.Settings as SystemSettings

@Composable
internal fun DevicesSection(
    activity: MainActivity,
    state: TeamState,
    settings: ServerSettings?,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    var leaving by rememberSaveable { mutableStateOf(false) }
    val session = activity.graph.session ?: return
    if (settings == null) Loading() else DevicesCard(activity, state, settings.sessions)
    LockCard(activity)
    AssistantCard(activity)
    CarCard(activity)
    VersionCard(activity, state)
    // Who owns the server has its name and account with the server.
    if (!state.owns) ServerNameLine(activity, state)
    if (leaving) {
        Card(edge = colors.red) {
            Title(w.app_leaveTitle, size = LetterSizes.s16)
            Say(if (session.server.computer != null) w.app_account_leaveText else w.app_leaveText, color = colors.muted)
            Button(w.app_leave, { leaveServer(activity) }, Modifier.fillMaxWidth().testTag("leaveNow"), Look.Strong)
            Button(w.cancel, { leaving = false }, Modifier.fillMaxWidth())
        }
    } else {
        Button(w.app_leave, { leaving = true }, Modifier.fillMaxWidth().testTag("leave"))
    }
}

@Composable
internal fun ProvidersSection(
    activity: MainActivity,
    state: TeamState,
    settings: ServerSettings?,
) {
    // Accounts and the limit are of who owns the server; what is only on the web is listed under them.
    if (!state.owns) return
    if (settings == null) {
        Loading()
        return
    }
    AccountsCard(activity, settings)
    LimitCard(activity, state, settings)
}

@Composable
internal fun ServerSection(
    activity: MainActivity,
    state: TeamState,
    settings: ServerSettings?,
) {
    // Coming in again makes a new session, which is asked too; what was open in the card stays.
    val care = rememberSaveableStateHolder()
    if (state.owns) {
        if (settings == null) {
            Loading()
        } else {
            care.SaveableStateProvider(state.workspace?.serverName.orEmpty()) { ServerCareCard(activity, state, settings) }
        }
        ServerNameLine(activity, state)
    }
    if (state.manages) ReportsCard(activity, state)
}

@Composable
internal fun Loading() = Say(pageWords().settingsPage_loading, color = LocalColors.current.muted)

/** The server by its name, and never by its address. */
@Composable
private fun ServerNameLine(
    activity: MainActivity,
    state: TeamState,
) {
    val w = LocalWords.current
    val graph = activity.graph
    val session = graph.session ?: return
    Card {
        Title(w.app_server, size = LetterSizes.s16)
        if (session.server.computer != null) {
            Say(session.server.label)
            graph.keeper.signed()?.let { Say(it.email, size = LetterSizes.s13, color = LocalColors.current.muted) }
        } else {
            Say(state.workspace?.serverName ?: "anarchy")
        }
    }
}

@Composable
private fun LockCard(activity: MainActivity) {
    val w = LocalWords.current
    val choices = activity.graph.choices
    Card {
        Title(w.app_lockTitle, size = LetterSizes.s16)
        var missing by remember { mutableStateOf(false) }
        if (missing) Failure(w.app_lockMissing)
        Switch(w.app_lock, choices.lock) { on ->
            missing = on && !activity.getSystemService(KeyguardManager::class.java).isDeviceSecure
            if (!missing) {
                choices.lock(on)
                activity.guard()
            }
        }
        Say(w.app_lockNote, size = LetterSizes.s13, color = LocalColors.current.muted)
    }
}

/** Whether the button of the assistant of the phone opens this app, chosen in a page of Android. */
@Composable
private fun AssistantCard(activity: MainActivity) {
    val w = LocalWords.current
    var chosen by remember { mutableStateOf(false) }
    // Looked at again when the person comes back from the page of Android. Not told by the focus of
    // the window: nothing is composed while the screen is away, so it would be seen as never lost.
    LifecycleResumeEffect(Unit) {
        chosen = VoiceInteractionService.isActiveService(activity, ComponentName(activity, AssistService::class.java))
        onPauseOrDispose {}
    }
    Card {
        Title(w.app_assistantTitle, size = LetterSizes.s16)
        Say(if (chosen) w.app_assistantOn else w.app_assistantOff)
        Say(w.app_assistantNote, size = LetterSizes.s13, color = LocalColors.current.muted)
        Button(w.app_assistantChoose, {
            // Not every phone has the page of the assistant by itself.
            runCatching { activity.startActivity(Intent(SystemSettings.ACTION_VOICE_INPUT_SETTINGS)) }
                .onFailure { activity.startActivity(Intent(SystemSettings.ACTION_MANAGE_DEFAULT_APPS_SETTINGS)) }
        }, Modifier.fillMaxWidth().testTag("assistant"))
    }
}

/** The screens of the car that are still in trial: off until the person turns them on. */
@Composable
private fun CarCard(activity: MainActivity) {
    val w = LocalWords.current
    val graph = activity.graph
    var denied by remember { mutableStateOf(false) }
    // A call needs the microphone, and the system asks every call for a notice.
    val needed =
        listOfNotNull(
            Manifest.permission.RECORD_AUDIO,
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) Manifest.permission.POST_NOTIFICATIONS else null,
        )
    val permission =
        rememberLauncherForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) { granted ->
            denied = granted.values.any { !it }
            if (!denied) graph.carTrial(true)
        }
    Card {
        Switch(w.app_carTrial, graph.choices.carTrial) { on ->
            if (on) permission.launch(needed.toTypedArray()) else graph.carTrial(false)
        }
        Say(w.app_carTrialNote, size = LetterSizes.s13, color = LocalColors.current.muted)
        if (denied) Failure(w.app_carDenied)
    }
}
