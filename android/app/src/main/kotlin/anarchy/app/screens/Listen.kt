// Hearing what a bot wrote, and what the person recorded (web/src/voice).
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.IconButton
import anarchy.app.ui.Say
import anarchy.app.ui.stopwatch
import anarchy.shared.contract.Attachment
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.voice.HEARD_RATE
import anarchy.shared.voice.WAV_HEADER
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp

/** The rate of what the server speaks, raw. */
private const val SPOKEN_RATE = 24_000
private const val BYTES_PER_MS = HEARD_RATE * 2 / 1_000

/** The look of a sound, not its own: a shape that says it is one. */
private fun bars(count: Int) = List(count) { at -> 0.3f + (at * 7 % 10) / 14f }

/** Starts what the server speaks at `path`, or pauses it. */
fun speak(
    activity: MainActivity,
    key: String,
    path: String,
    language: String,
) {
    val session = activity.graph.session ?: return
    val spoken = if (language.startsWith("pt")) "pt" else "en"
    activity.graph.player.toggle(key, SPOKEN_RATE, 0) { session.sound("$path?language=$spoken") }
}

/** Starts what a bot wrote sounding, or pauses it. */
fun listenTo(
    activity: MainActivity,
    messageId: String,
    language: String,
) = speak(activity, messageId, "/speak/$messageId", language)

/**
 * Under an answer. `spoken`: the question was spoken, so the button is in sight; otherwise it is
 * behind a long press on the name of the bot.
 */
@Composable
fun Listen(
    activity: MainActivity,
    messageId: String,
    spoken: Boolean,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    val player = activity.graph.player
    if (player.key == messageId) {
        Row(
            Modifier
                .height(48.dp)
                .background(colors.card, CircleShape)
                .border(1.dp, colors.line, CircleShape)
                .padding(start = 2.dp, end = 16.dp),
            Arrangement.spacedBy(12.dp),
            Alignment.CenterVertically,
        ) {
            IconButton(
                if (player.paused) Icons.play else Icons.pause,
                if (player.paused) w.voice_resume else w.voice_pause,
                { listenTo(activity, messageId, w.language) },
                size = 44.dp,
                drawn = 16.dp,
                fill = colors.strong,
                ink = colors.onStrong,
            )
            Wave(bars(14), colors.violet, Modifier.width(96.dp).height(20.dp))
            Say(stopwatch(player.elapsed), size = LetterSizes.s13, color = colors.muted)
        }
    } else if (spoken) {
        Row(
            Modifier
                .heightIn(min = 48.dp)
                .clip(CircleShape)
                .background(colors.panel)
                .border(1.dp, colors.line, CircleShape)
                .clickable(role = Role.Button) { listenTo(activity, messageId, w.language) }
                .testTag("listen")
                .padding(horizontal = 16.dp),
            Arrangement.spacedBy(8.dp),
            Alignment.CenterVertically,
        ) {
            Icon(Icons.volume, colors.ink, size = 16.dp)
            Say(w.voice_listen, weight = FontWeight.Medium)
        }
    }
    if (player.failed == messageId) Failure(w.voice_unspeakable)
}

/** A recording of the person, above what was understood of it, in the bubble of the message. */
@Composable
fun Recorded(
    activity: MainActivity,
    recording: Attachment,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    val player = activity.graph.player
    val current = player.key == recording.id
    val playing = current && !player.paused
    Row(
        Modifier.width(240.dp).padding(bottom = 8.dp),
        Arrangement.spacedBy(12.dp),
        Alignment.CenterVertically,
    ) {
        IconButton(
            if (playing) Icons.pause else Icons.play,
            if (playing) w.voice_pause else w.voice_play,
            {
                val session = activity.graph.session ?: return@IconButton
                player.toggle(recording.id, HEARD_RATE, WAV_HEADER) { session.sound("/files/${recording.id}") }
            },
            size = 44.dp,
            drawn = 16.dp,
            fill = colors.onStrong,
            ink = colors.strong,
        )
        Wave(bars(18), colors.onStrong, Modifier.weight(1f).height(26.dp))
        val length = (recording.bytes - WAV_HEADER) / BYTES_PER_MS
        Say(stopwatch(if (current) player.elapsed else length), size = LetterSizes.s13, color = colors.onStrong)
    }
    if (player.failed == recording.id) Say(w.voice_unspeakable, size = LetterSizes.s13, color = colors.onStrong)
}
