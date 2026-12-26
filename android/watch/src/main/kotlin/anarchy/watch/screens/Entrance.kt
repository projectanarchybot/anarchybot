// Coming in: with what the phone asks for and carries, or, while there is no service of accounts, by the address and the
// six digits.
package anarchy.watch.screens

import anarchy.shared.link.Address
import anarchy.shared.link.Behind
import anarchy.shared.link.Entry
import anarchy.shared.link.Invitation
import anarchy.shared.link.Paired
import anarchy.shared.link.Server
import anarchy.shared.link.addressOf
import anarchy.shared.link.behind
import anarchy.shared.link.server
import anarchy.shared.look.LocalWords
import anarchy.shared.look.Mark
import anarchy.shared.look.named
import anarchy.watch.MainActivity
import anarchy.watch.graph
import anarchy.watch.notify.FromPhone
import anarchy.watch.ui.Colors
import anarchy.watch.ui.Line
import anarchy.watch.ui.Pill
import anarchy.watch.ui.Say
import anarchy.watch.ui.Screen
import anarchy.watch.ui.Small
import anarchy.watch.ui.Strong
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

private const val DIGITS = 6

@Composable
fun Entrance(activity: MainActivity) {
    val graph = activity.graph
    val w = LocalWords.current
    val scope = rememberCoroutineScope()
    var byCode by rememberSaveable { mutableStateOf(false) }
    var address by rememberSaveable { mutableStateOf("") }
    var code by rememberSaveable { mutableStateOf("") }
    var said by remember { mutableStateOf("") }
    var busy by remember { mutableStateOf(false) }
    var unknown by remember { mutableStateOf<Pair<Address.Good, String>?>(null) }
    var behind by rememberSaveable { mutableStateOf<Behind?>(null) }

    fun knock(
        to: Address.Good,
        with: String,
        print: String?,
    ) {
        busy = true
        said = ""
        scope.launch {
            val entry = withContext(Dispatchers.IO) { graph.door(print).enter(to, with) }
            busy = false
            when (entry) {
                is Entry.In -> graph.enter(entry.server)
                Entry.Wrong -> said = w.enter_wrong
                is Entry.Locked -> said = w.enter_tooMany(entry.seconds.toInt())
                Entry.Unreachable -> said = w.enter_unreachable
                is Entry.Unknown -> unknown = to to entry.print
            }
        }
    }

    fun come(
        text: String,
        with: String,
        print: String? = null,
    ) {
        when (val to = addressOf(text)) {
            Address.Bad -> said = w.app_badAddress
            Address.Open -> said = w.app_openAddress
            is Address.Good -> knock(to, with, print)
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
            // The phone is trusted for the print it kept: it is the one the person compared there.
            else -> come(origin, given, invitation.print)
        }
    }

    LaunchedEffect(Unit) { FromPhone.invitations.collect(::invited) }

    val typeAddress = typing(w.app_address) { address = it.trim() }
    val typeCode = typing(w.enter_code) { code = it.filter(Char::isDigit).take(DIGITS) }

    behind?.let {
        BackHandler { behind = null }
        if (it == Behind.Watch) WatchOld() else PhoneOld()
        return
    }

    Screen {
        val shown = unknown
        if (shown != null) {
            Strong(w.app_printTitle, 15f, 20f)
            Small(w.app_printText)
            Say(shown.second, 12f, 17f)
            Pill(w.app_printSame, strong = true, width = 172.dp) {
                unknown = null
                knock(shown.first, code, shown.second)
            }
        } else if (byCode) {
            Line(w.app_address, address.ifEmpty { w.app_addressHint }, typeAddress)
            Line(w.enter_code, code.ifEmpty { null }, typeCode)
            if (said.isNotEmpty()) Small(said, Colors.red)
            Pill(w.enter_button, strong = true, enabled = !busy && address.isNotEmpty() && code.length == DIGITS) { come(address, code) }
        } else {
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
            // Through the account nothing is ever typed on the watch.
            if (graph.site == null) {
                Pill(w.app_watch_enterByCode, width = 188.dp) {
                    said = ""
                    byCode = true
                }
            }
        }
    }
}
