// Coming in: with what the phone asks for and carries. Nothing is typed on the watch.
package anarchy.watch.screens

import anarchy.shared.link.Behind
import anarchy.shared.link.Entry
import anarchy.shared.link.Invitation
import anarchy.shared.link.Paired
import anarchy.shared.link.Server
import anarchy.shared.link.behind
import anarchy.shared.link.server
import anarchy.shared.look.LocalWords
import anarchy.shared.look.Mark
import anarchy.shared.look.named
import anarchy.watch.MainActivity
import anarchy.watch.graph
import anarchy.watch.notify.FromPhone
import anarchy.watch.ui.Colors
import anarchy.watch.ui.Pill
import anarchy.watch.ui.Screen
import anarchy.watch.ui.Small
import androidx.activity.compose.BackHandler
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

@Composable
fun Entrance(activity: MainActivity) {
    val graph = activity.graph
    val w = LocalWords.current
    val scope = rememberCoroutineScope()
    var said by remember { mutableStateOf("") }
    var busy by remember { mutableStateOf(false) }
    var behind by rememberSaveable { mutableStateOf<Behind?>(null) }

    /** With the code the phone had from the server, and the print it kept: the one the person compared there. */
    fun come(
        origin: String,
        with: String,
        print: String?,
    ) {
        busy = true
        said = ""
        scope.launch {
            val entry = withContext(Dispatchers.IO) { graph.door(print).enter(origin, with) }
            busy = false
            when (entry) {
                is Entry.In -> graph.enter(entry.server)
                Entry.Wrong -> said = w.enter_wrong
                is Entry.Locked -> said = w.enter_tooMany(entry.seconds.toInt())
                Entry.Unreachable -> said = w.enter_unreachable
            }
        }
    }

    /** With the ticket the phone had from the account, and the code it had from the server. */
    fun bring(
        server: Server,
        ticket: String,
        with: String,
    ) {
        busy = true
        said = ""
        scope.launch {
            val entry = withContext(Dispatchers.IO) { graph.door(server).bring(server, ticket, with) }
            busy = false
            if (entry is Entry.In) graph.enter(server.copy(cookie = entry.server.cookie)) else said = w.enter_unreachable
        }
    }

    fun invited(invitation: Invitation) {
        val origin = invitation.origin
        val given = invitation.code
        val ticket = invitation.ticket
        busy = false
        behind = invitation.behind()
        if (behind != null) return
        when {
            origin == null || given == null -> said = w.app_watch_unlockPhone
            ticket != null -> bring(invitation.server(origin), ticket, given)
            else -> come(origin, given, invitation.print)
        }
    }

    LaunchedEffect(Unit) { FromPhone.invitations.collect(::invited) }

    behind?.let {
        BackHandler { behind = null }
        if (it == Behind.Watch) WatchOld() else PhoneOld()
        return
    }

    Screen {
        Mark(Colors.ink, { Colors.named(it) }, size = 52.dp)
        if (said.isNotEmpty()) Small(said, Colors.red)
        Pill(w.app_watch_enterByPhone, strong = true, width = 188.dp, enabled = !busy) {
            busy = true
            said = ""
            Paired.send(activity, Paired.ENTER, failed = {
                busy = false
                said = w.app_watch_noPhone
            })
        }
    }
}
