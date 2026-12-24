// Talking instead of writing: the microphone of a box, and the recording that takes its place
// (web/src/voice). The microphone is asked for on the first use only.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.IconButton
import anarchy.app.ui.Lit
import anarchy.app.ui.Look
import anarchy.app.ui.Say
import anarchy.app.ui.stopwatch
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.state.TeamState
import anarchy.shared.state.newId
import anarchy.shared.voice.Capture
import android.Manifest
import android.content.pm.PackageManager
import android.os.SystemClock
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/** Shorter than this and the press was a tap: what is said goes to the field. */
private const val TAP_MS = 400L

/** One file of this length is taken by the server, with room to spare. */
private const val LONGEST_MS = 600_000L
private const val EVERY_MS = 100L
private const val BARS = 24

/** The finger is down, a tap asked for the words in the field, or the recording goes as it is. */
private enum class Talking { Hold, Dictate, Send }

/** What was said, after what a field holds: without the full stop a sentence is given. */
fun dictated(
    typed: String,
    said: String,
): String = listOf(typed.trim(), said.trim().trimEnd('.', '!', '?', '…')).filter { it.isNotEmpty() }.joinToString(" ")

/**
 * A box one may talk into. `box` draws it, given its microphone; `dictate` gets the words for the
 * field, `spoken` a recording already kept as the voice of a message of `to`, or of a new one.
 */
@Composable
fun Talk(
    activity: MainActivity,
    state: TeamState,
    to: String?,
    dictate: (String) -> Unit,
    spoken: (conversationId: String, messageId: String, text: String) -> Unit,
    box: @Composable (mic: (@Composable () -> Unit)?) -> Unit,
) {
    val w = LocalWords.current
    val voice = state.workspace?.voice.takeUnless { state.watches }
    var talking by remember { mutableStateOf<Talking?>(null) }
    var installing by rememberSaveable { mutableStateOf(false) }
    var denied by remember { mutableStateOf(false) }
    val permission =
        rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { denied = !it }

    // The gesture and the effect keep what they were given the first time.
    val now by rememberUpdatedState(voice)

    /** Listens, unless something has to be answered first. */
    fun begin(how: Talking) {
        denied = false
        when {
            now == "off" -> installing = true
            activity.checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED ->
                permission.launch(Manifest.permission.RECORD_AUDIO)
            else -> talking = how
        }
    }
    // The shortcut of the icon starts listening at once, never behind the lock.
    val locked = activity.graph.locked
    LaunchedEffect(activity.talking, voice != null, locked) {
        if (!activity.talking || voice == null || locked) return@LaunchedEffect
        activity.talking = false
        begin(Talking.Dictate)
    }

    val mic: @Composable () -> Unit = {
        val colors = LocalColors.current
        Box(
            Modifier
                .size(48.dp)
                .clip(CircleShape)
                .background(colors.field)
                .testTag("talk")
                .pointerInput(Unit) {
                    detectTapGestures(onPress = {
                        val pressed = SystemClock.uptimeMillis()
                        begin(Talking.Hold)
                        if (talking != Talking.Hold) return@detectTapGestures
                        val released = tryAwaitRelease()
                        if (talking == Talking.Hold) {
                            val tapped = !released || SystemClock.uptimeMillis() - pressed < TAP_MS
                            talking = if (tapped) Talking.Dictate else Talking.Send
                        }
                    })
                }.semantics {
                    role = Role.Button
                    contentDescription = w.talk
                    // A screen reader has no holding down.
                    onClick {
                        begin(Talking.Dictate)
                        true
                    }
                },
            Alignment.Center,
        ) { Icon(Icons.mic, colors.ink, size = 20.dp) }
    }

    Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
        if (denied) Failure(w.app_noMicrophone)
        Box(Modifier.fillMaxWidth(), Alignment.Center) {
            // The box stays under the recording, so that the finger on its microphone is not lost.
            val hidden = if (talking == null) Modifier else Modifier.alpha(0f).clearAndSetSemantics {}
            Box(hidden) { box(mic.takeIf { voice != null }) }
            talking?.let { mode ->
                Recorder(activity, mode == Talking.Dictate, mode == Talking.Send, to, dictate, spoken, {
                    talking = Talking.Send
                }) { talking = null }
            }
        }
    }
    if (installing) VoiceSheet(activity, state) { installing = false }
}

/** `writing`: the words go to the field. `sending`: the finger was lifted, and the recording goes. */
@Composable
private fun Recorder(
    activity: MainActivity,
    writing: Boolean,
    sending: Boolean,
    to: String?,
    dictate: (String) -> Unit,
    spoken: (conversationId: String, messageId: String, text: String) -> Unit,
    send: () -> Unit,
    close: () -> Unit,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    val scope = rememberCoroutineScope()
    var capture by remember { mutableStateOf<Capture?>(null) }
    var understanding by remember { mutableStateOf(false) }
    var problem by remember { mutableStateOf("") }
    var levels by remember { mutableStateOf(List(BARS) { 0f }) }
    var elapsed by remember { mutableLongStateOf(0) }

    fun finish() {
        val taken = capture ?: return
        capture = null
        understanding = true
        val recording = taken.stop()
        val session = activity.graph.session
        if (recording == null || session == null) {
            problem = w.voice_unheard
            return
        }
        val asText = writing
        val conversationId = to ?: newId()
        val messageId = newId()
        scope.launch {
            val heard =
                if (asText) session.hear(recording) else session.hear(recording, conversationId, messageId)
            val text = heard?.text?.trim()
            when {
                text == null -> problem = w.voice_failedToHear
                text.isEmpty() -> problem = w.voice_unheard
                else -> {
                    if (asText) dictate(text) else spoken(conversationId, messageId, text)
                    close()
                }
            }
        }
    }

    BackHandler(enabled = !understanding, onBack = close)
    DisposableEffect(Unit) {
        // Nothing sounds over what is being said.
        activity.graph.player.stop()
        capture = Capture.open()
        if (capture == null) problem = w.app_noMicrophone
        onDispose { capture?.cancel() }
    }
    LaunchedEffect(capture) {
        val open = capture ?: return@LaunchedEffect
        val started = SystemClock.uptimeMillis()
        while (true) {
            delay(EVERY_MS)
            levels = levels.drop(1) + open.level
            elapsed = SystemClock.uptimeMillis() - started
            if (elapsed >= LONGEST_MS) finish()
        }
    }
    LaunchedEffect(sending, capture) { if (sending && capture != null) finish() }

    Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(10.dp), Alignment.CenterHorizontally) {
        if (problem.isNotEmpty()) {
            Row(
                Modifier
                    .fillMaxWidth()
                    .background(colors.redSoft, RoundedCornerShape(18.dp))
                    .padding(start = 16.dp, end = 4.dp)
                    .semantics { liveRegion = LiveRegionMode.Assertive },
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Say(problem, Modifier.weight(1f).padding(vertical = 10.dp), color = colors.redInk)
                Button(w.voice_close, close, look = Look.Quiet, height = 44.dp)
            }
            return@Column
        }
        Lit(Modifier.fillMaxWidth()) {
            Row(
                Modifier
                    .fillMaxWidth()
                    .background(colors.pill, CircleShape)
                    .padding(8.dp)
                    .testTag("recorder"),
                Arrangement.spacedBy(12.dp),
                Alignment.CenterVertically,
            ) {
                if (understanding) {
                    Say(
                        w.voice_understanding,
                        Modifier.weight(1f).padding(vertical = 12.dp).semantics { liveRegion = LiveRegionMode.Polite },
                        color = colors.pillMuted,
                        align = TextAlign.Center,
                    )
                    return@Row
                }
                IconButton(Icons.trash, w.voice_discard, close, size = 44.dp, fill = colors.pillField, ink = Color.White)
                Wave(levels, colors.pillBlue, Modifier.weight(1f).height(34.dp))
                Say(
                    stopwatch(elapsed),
                    Modifier.semantics { contentDescription = "${w.voice_recording} ${stopwatch(elapsed)}" },
                    LetterSizes.s18,
                    colors.pillGreen,
                    FontWeight.Medium,
                )
                IconButton(
                    if (writing) Icons.check else Icons.arrowUp,
                    if (writing) w.voice_write else w.voice_send,
                    ::finish,
                    Modifier.testTag("recorded"),
                    size = 44.dp,
                    fill = Color.White,
                    ink = Color.Black,
                )
            }
        }
        if (!understanding) {
            Say(if (writing) w.voice_pick else w.voice_release, size = LetterSizes.s13, color = colors.muted)
            if (writing) Button(w.voice_asAudio, send, look = Look.Quiet, height = 44.dp)
        }
    }
}

/** Bars as high as it was loud, side by side. */
@Composable
fun Wave(
    levels: List<Float>,
    tone: Color,
    modifier: Modifier = Modifier,
) {
    Canvas(modifier) {
        val step = size.width / levels.size
        levels.forEachIndexed { at, level ->
            val tall = (size.height * level).coerceAtLeast(step / 2)
            drawRoundRect(
                tone,
                Offset(at * step, (size.height - tall) / 2),
                Size(step / 2, tall),
                CornerRadius(step / 4),
            )
        }
    }
}
