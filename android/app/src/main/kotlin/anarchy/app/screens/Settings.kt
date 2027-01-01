// The settings this part has: who is in, the server, the look, the notices and leaving.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.assistant.AssistService
import anarchy.app.graph
import anarchy.app.notify.Alive
import anarchy.app.notify.Deliverer
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.Look
import anarchy.app.ui.Say
import anarchy.app.ui.Switch
import anarchy.app.ui.Title
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.pageWords
import android.Manifest
import android.app.KeyguardManager
import android.content.ComponentName
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.service.voice.VoiceInteractionService
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.LifecycleResumeEffect
import android.provider.Settings as SystemSettings

@Composable
fun SettingsScreen(
    activity: MainActivity,
    way: Way,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    val graph = activity.graph
    val choices = graph.choices
    val session = graph.session ?: return
    val state by session.state.collectAsState()
    var leaving by rememberSaveable { mutableStateOf(false) }
    var denied by remember { mutableStateOf(false) }

    Section(w.settings, way, state) {
        Column(
            Modifier
                .fillMaxWidth()
                .weight(1f)
                .verticalScroll(rememberScrollState())
                .padding(16.dp),
            Arrangement.spacedBy(14.dp),
        ) {
            Card {
                Title(w.you, size = LetterSizes.s16)
                Say(state.myName.ifEmpty { w.owner })
            }
            Card {
                Title(w.app_server, size = LetterSizes.s16)
                // By its name, and never by its address.
                if (session.server.computer != null) {
                    Say(session.server.label)
                    graph.keeper.signed()?.let { Say(it.email, size = LetterSizes.s13, color = colors.muted) }
                } else {
                    Say(state.workspace?.serverName ?: "anarchy")
                }
            }
            VersionCard(activity, state)
            Card {
                Title(w.app_chooseLook, size = LetterSizes.s16)
                Say(w.settingsPage_groups["tema"].orEmpty(), size = LetterSizes.s13, color = colors.muted)
                Choice(w.themes.toList(), choices.theme) { choices.theme(it) }
                Say(w.settingsPage_groups["idioma"].orEmpty(), size = LetterSizes.s13, color = colors.muted)
                val language = if (graph.language().startsWith("pt")) "pt-BR" else "en"
                Choice(listOf("pt-BR" to w.app_portuguese, "en" to w.app_english), language) { choices.language(it) }
                BackgroundChoice(activity, state)
            }
            Card {
                Title(w.app_notices, size = LetterSizes.s16)
                val deliverer = remember(choices.notices) { Deliverer.name(activity) }
                Say(deliverer?.let(w::app_noticesBy) ?: w.app_noticesNone, color = colors.muted)
                if (denied) Failure(w.app_noticesDenied)

                fun turnOn() {
                    choices.notices(true)
                    Deliverer.register(activity)
                }
                val permission =
                    rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
                        denied = !granted
                        if (granted) turnOn()
                    }

                fun ask(then: () -> Unit) {
                    val granted =
                        Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU ||
                            activity.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED
                    if (granted) then() else permission.launch(Manifest.permission.POST_NOTIFICATIONS)
                }
                Switch(w.app_noticesTurnOn, choices.notices) { on ->
                    if (on) {
                        ask(::turnOn)
                    } else {
                        choices.notices(false)
                        Deliverer.unregister(activity)
                    }
                }
                Switch(w.app_noticesKeep, choices.keepOpen) { on ->
                    choices.keepOpen(on)
                    if (on) ask { Alive.start(activity) } else Alive.stop(activity)
                }
                Say(w.app_noticesKeepNote, size = LetterSizes.s13, color = colors.muted)
            }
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
                Say(w.app_lockNote, size = LetterSizes.s13, color = colors.muted)
            }
            HeardCard(activity, state)
            AssistantCard(activity)
            CarCard(activity)
            ServerCards(activity, state, way)
            if (state.manages) ReportsCard(activity, state)
            if (!state.owns) AccountCard(activity)
            // The store asks for it inside the app too.
            Button(pages.account_privacy, { open(activity, pages.account_privacyPage) }, Modifier.fillMaxWidth().testTag("privacy"))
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
    }
}

/** Forgets the server on this phone, with what tells it of things. */
internal fun leaveServer(activity: MainActivity) {
    Alive.stop(activity)
    Deliverer.unregister(activity)
    activity.graph.leave()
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

/** One of a few, side by side; they go on to the next line when the letters are large. */
@Composable
fun Choice(
    options: List<Pair<String, String>>,
    chosen: String,
    choose: (String) -> Unit,
) {
    FlowRow(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp), Arrangement.spacedBy(8.dp)) {
        options.forEach { (value, label) ->
            Button(label, { choose(value) }, look = if (value == chosen) Look.Strong else Look.Outline, height = 44.dp)
        }
    }
}
