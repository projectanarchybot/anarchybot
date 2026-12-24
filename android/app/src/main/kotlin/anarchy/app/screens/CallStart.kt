// Making a call from a screen: the microphone is asked for at that moment, and the notice of the
// call with it; then the call is made and its screen is opened.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.call.From
import anarchy.app.call.LiveCall
import anarchy.app.call.PhoneStanding
import anarchy.app.graph
import anarchy.shared.link.LinkState
import android.Manifest
import android.content.pm.PackageManager
import android.os.Build
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.core.telecom.CallAttributesCompat

private class Wanted(
    val conversationId: String,
    val agentId: String,
    val from: From,
)

/**
 * Calls the bot of a conversation, joins the meeting of its group, takes the call that rings or
 * brings here the one on another device. `shown` opens the screen of the call.
 */
@Composable
fun rememberCaller(
    activity: MainActivity,
    shown: (String) -> Unit,
): (String, String, From) -> Unit {
    val graph = activity.graph
    var wanted by remember { mutableStateOf<Wanted?>(null) }

    fun make(want: Wanted) {
        val id = want.conversationId
        val going = graph.call
        val state =
            graph.session
                ?.state
                ?.value ?: return
        graph.callProblem = null
        when {
            // The one that rings is already held by the system, and is only answered.
            going != null -> {
                going.answer()
                shown(going.conversationId)
                return
            }

            activity.checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED -> {
                graph.callProblem = id to graph.words().app_carDenied
            }

            state.link != LinkState.Online -> {
                graph.callFailed(id)
            }

            else -> {
                val meeting = (state.conversations[id]?.agentIds?.size ?: 1) > 1
                val name = state.conversations[id]?.title?.takeIf { meeting } ?: state.agent(want.agentId).name
                // A meeting is looked at; a call with one bot is had by the ear.
                val type = if (meeting) CallAttributesCompat.CALL_TYPE_VIDEO_CALL else CallAttributesCompat.CALL_TYPE_AUDIO_CALL
                val made =
                    LiveCall.start(activity, id, want.agentId, name, want.from, PhoneStanding, type) { graph.callFailed(id) }
                if (!made) graph.callFailed(id)
            }
        }
        shown(id)
    }

    val permissions =
        rememberLauncherForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) {
            wanted?.let(::make)
            wanted = null
        }
    return { conversationId, agentId, from ->
        val want = Wanted(conversationId, agentId, from)
        val needed =
            listOfNotNull(
                Manifest.permission.RECORD_AUDIO,
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) Manifest.permission.POST_NOTIFICATIONS else null,
            ).filter { activity.checkSelfPermission(it) != PackageManager.PERMISSION_GRANTED }
        if (needed.isEmpty()) {
            make(want)
        } else {
            wanted = want
            permissions.launch(needed.toTypedArray())
        }
    }
}
