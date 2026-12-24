// What the voice is, what it downloads to the server and how far that is (web/src/voice/VoiceDialog.svelte).
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Look
import anarchy.app.ui.Say
import anarchy.app.ui.Segments
import anarchy.app.ui.Sheet
import anarchy.app.ui.Submit
import anarchy.shared.contract.Command
import anarchy.shared.contract.Commands
import anarchy.shared.contract.VoiceStatus
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.BotFace
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.shared.state.Questions
import anarchy.shared.state.TeamState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay

private val LOCAL = setOf("localhost", "127.0.0.1", "[::1]")

/** How far a download is, in this many bars. */
private const val STEPS = 20

@Composable
fun VoiceSheet(
    activity: MainActivity,
    state: TeamState,
    onClose: () -> Unit,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    val status = state.readAs("voice", VoiceStatus.serializer())
    // Asked for as long as this is open: a download says by itself how far it is to nobody.
    LaunchedEffect(Unit) {
        while (true) {
            activity.graph.tell { read(Questions.voice) }
            delay(SECOND_MS)
        }
    }

    fun tell(command: Command) =
        activity.graph.tell {
            ask(command) { read(Questions.voice) }
        }
    val english = !w.language.startsWith("pt")
    Sheet(w.voice_title, onClose) {
        Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(10.dp), Alignment.CenterHorizontally) {
            BotFace("petals", colors.named("violet"), size = 120.dp, state = "listening")
            Say(w.voice_headline, size = LetterSizes.s22, weight = FontWeight.SemiBold, align = TextAlign.Center)
            val origin =
                activity.graph.session
                    ?.server
                    ?.origin
                    .orEmpty()
            val mine = origin.substringAfter("://").substringBeforeLast(':') in LOCAL
            Say(w.voice_runs(mine), color = colors.muted, align = TextAlign.Center)
        }
        status?.parts?.filter { english || it.kind != "english" }?.forEach { part ->
            val (art, name, by) =
                when (part.kind) {
                    "hearing" -> Triple(Icons.mic, w.voice_hearing, w.voice_hearingBy)
                    "speaking" -> Triple(Icons.volume, w.voice_speaking, w.voice_speakingBy)
                    "live" -> Triple(Icons.phone, w.voice_live, w.voice_liveBy)
                    else -> Triple(Icons.languages, w.voice_english, w.voice_englishBy)
                }
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                Icon(art, colors.ink, size = 28.dp)
                Column(Modifier.weight(1f)) {
                    Say(name, weight = FontWeight.SemiBold)
                    Say("${w.voice_size(part.bytes.toInt())}. $by", size = LetterSizes.s13, color = colors.muted)
                }
            }
        }
        when (status?.state) {
            null -> Unit
            "on" -> Say(w.voice_on, weight = FontWeight.Medium)
            "unable" -> Failure(w.voice_unable[status.why.orEmpty()].orEmpty())
            "installing" -> {
                val done = if (status.total == 0L) 0 else (status.done * STEPS / status.total).toInt()
                Segments(List(STEPS) { it < done }, colors.blue)
                Say(w.voice_getting(status.done.toInt(), status.total.toInt()), size = LetterSizes.s13, color = colors.muted)
                if (state.owns) Button(w.voice_cancel, { tell(Commands.voiceCancel()) }, look = Look.Quiet)
            }
            else -> {
                Failure(status.failed?.let { w.voice_failed[it] }.orEmpty())
                if (state.owns) {
                    Submit(w.voice_get, { tell(Commands.voiceInstall(english)) })
                    Button(w.voice_notNow, onClose, Modifier.fillMaxWidth(), Look.Quiet)
                } else {
                    Say(w.voice_ownerOnly, color = colors.muted)
                }
            }
        }
    }
}
