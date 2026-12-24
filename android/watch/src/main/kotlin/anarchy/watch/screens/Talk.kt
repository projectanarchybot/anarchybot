// Speaking: the watch hears and the server writes it down, to go as a message or to be noted.
package anarchy.watch.screens

import anarchy.shared.generated.Words
import anarchy.shared.look.LocalWords
import anarchy.shared.state.newId
import anarchy.shared.voice.Capture
import anarchy.watch.Page
import anarchy.watch.ui.Pill
import anarchy.watch.ui.Say
import anarchy.watch.ui.Screen
import anarchy.watch.ui.Small
import anarchy.watch.ui.Strong
import anarchy.watch.ui.Wave
import android.Manifest
import android.content.pm.PackageManager
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** What goes wrong with a recording: it is heard again, or there was nothing in it. */
private enum class Problem { NotUnderstood, Nothing }

private fun Problem.said(words: Words) =
    when (this) {
        Problem.NotUnderstood -> words.voice_failedToHear
        Problem.Nothing -> words.voice_unheard
    }

@Composable
fun Here.Talk(page: Page.Talk) {
    val w = LocalWords.current
    val agentId =
        page.agentId
            ?: state.workspace
                ?.conversations
                ?.find { it.id == page.conversationId }
                ?.agentIds
                ?.firstOrNull()
    if (agentId == null) {
        LaunchedEffect(Unit) { pages.replace(Page.Home) }
        return
    }
    val bot = state.agent(agentId)

    fun send(text: String) {
        val conversationId = page.conversationId ?: talkWith(agentId)
        if (conversationId != null) {
            graph.tell {
                open(conversationId)
                send(conversationId, text)
            }
            pages.replace(Page.Answer(conversationId))
        } else {
            val made = newId()
            graph.tell { create(listOf(agentId), text, made) }
            pages.replace(Page.Answer(made))
        }
    }

    Hearing(w.askMe, { listening -> Face(bot, 92.dp, if (listening) "listening" else "thinking") }, ::send)
}

/**
 * Listens as soon as it opens and gives `taken` what was said, or written. `face` is drawn above,
 * told whether it still listens, and `label` heads the keyboard.
 */
@Composable
fun Here.Hearing(
    label: String,
    face: @Composable (listening: Boolean) -> Unit,
    taken: (String) -> Unit,
) {
    val w = LocalWords.current
    val scope = rememberCoroutineScope()
    var capture by remember { mutableStateOf<Capture?>(null) }
    var recording by remember { mutableStateOf<ByteArray?>(null) }
    var problem by remember { mutableStateOf<Problem?>(null) }
    var understanding by remember { mutableStateOf(false) }

    fun understand(heard: ByteArray) {
        understanding = true
        problem = null
        scope.launch {
            val understood = session.hear(heard)
            understanding = false
            when {
                understood == null -> problem = Problem.NotUnderstood
                understood.text.isBlank() -> {
                    problem = Problem.Nothing
                    recording = null
                }
                else -> taken(understood.text)
            }
        }
    }

    fun listen() {
        problem = null
        recording = null
        capture = Capture.open()
    }

    val write = typing(label, taken)
    val permission = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { if (it) listen() }
    val voice = state.workspace?.voice == "on"
    LaunchedEffect(voice) {
        if (!voice) return@LaunchedEffect
        if (activity.checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED) {
            listen()
        } else {
            permission.launch(Manifest.permission.RECORD_AUDIO)
        }
    }
    DisposableEffect(Unit) {
        activity.awake(true)
        onDispose {
            activity.awake(false)
            capture?.cancel()
        }
    }

    val hearing = capture
    val finish: (() -> Unit)? =
        hearing?.let {
            {
                capture = null
                scope.launch {
                    val heard = withContext(Dispatchers.IO) { it.stop() }
                    if (heard != null) {
                        recording = heard
                        understand(heard)
                    }
                }
            }
        }
    Screen(gap = 10.dp, tap = finish, tapLabel = w.app_watch_tapToSend) {
        face(!understanding)
        val failed = problem
        when {
            hearing != null -> {
                Strong(w.call_states["listening"].orEmpty(), 17f, 23f)
                Wave()
                Small(w.app_watch_tapToSend)
            }
            understanding -> Wave(moving = false)
            else -> {
                if (!voice) Say(w.app_voiceOff) else failed?.let { Say(it.said(w)) }
                if (voice) {
                    Pill(if (recording == null) w.app_watch_talk else w.pill_retry) {
                        recording?.let(::understand) ?: listen()
                    }
                }
                Pill(w.app_watch_write, onClick = write)
            }
        }
    }
}
