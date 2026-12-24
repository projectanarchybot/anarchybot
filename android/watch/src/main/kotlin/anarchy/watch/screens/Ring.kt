// A bot that calls, on the whole screen, until the person takes it or says not now. Nothing is
// heard before it is taken.
package anarchy.watch.screens

import anarchy.shared.contract.CallCommands
import anarchy.shared.contract.Ringing
import anarchy.shared.generated.Icons
import anarchy.shared.link.LinkState
import anarchy.shared.look.LocalWords
import anarchy.watch.notify.OF_A_CALL
import anarchy.watch.notify.RING_MS
import anarchy.watch.ui.Ball
import anarchy.watch.ui.Colors
import anarchy.watch.ui.Screen
import anarchy.watch.ui.Small
import anarchy.watch.ui.Strong
import android.media.AudioAttributes
import android.os.VibrationEffect
import android.os.Vibrator
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay

@Composable
fun Here.Ringing(ringing: Ringing) {
    val w = LocalWords.current
    val bot = state.agent(ringing.agentId)
    val online = state.link == LinkState.Online
    val call = caller()

    fun take() {
        graph.dismissed = ringing.id
        call(ringing.conversationId, ringing.id)
    }

    // Said on the notice: taken as soon as the screen is here and the server is reached.
    LaunchedEffect(graph.answering, online) {
        if (online && graph.answering == ringing.id) {
            graph.answering = null
            take()
        }
    }
    // Without the server there is no telling when it stops, and it rings no longer than this.
    LaunchedEffect(online) {
        if (online) return@LaunchedEffect
        delay(RING_MS)
        graph.dismissed = ringing.id
    }
    Shaking(online)

    Screen(gap = 8.dp) {
        Face(bot, 92.dp, "waiting")
        Strong(bot.name)
        Small(if (online) w.app_watch_isCalling else w.call_states["onHold"].orEmpty())
        Row(horizontalArrangement = Arrangement.spacedBy(34.dp)) {
            Ball(Icons.phoneOff, w.call_notNow, Colors.red, 56.dp) {
                graph.dismissed = ringing.id
                graph.tell { ask(CallCommands.decline(ringing.id)) }
            }
            Ball(Icons.phone, w.call_answer, Colors.green, 56.dp, ::take)
        }
    }
}

/** As a call that comes in, which "Não perturbe" of the system silences. */
@Composable
private fun Here.Shaking(on: Boolean) {
    val context = LocalContext.current
    DisposableEffect(on) {
        activity.awake(true)
        val vibrator = context.getSystemService(Vibrator::class.java)
        if (on) {
            val usage = AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_NOTIFICATION_RINGTONE).build()
            @Suppress("DEPRECATION")
            vibrator.vibrate(VibrationEffect.createWaveform(OF_A_CALL, 0), usage)
        }
        onDispose {
            vibrator.cancel()
            activity.awake(false)
        }
    }
}
