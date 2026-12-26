// What the phone does for the watch: it brings it in with a code, shows its notices on it and takes
// off the ones answered there.
package anarchy.app.wear

import anarchy.app.graph
import anarchy.app.notify.Notice
import anarchy.app.notify.Notices
import anarchy.shared.contract.Commands
import anarchy.shared.contract.Pairing
import anarchy.shared.contract.Wire
import anarchy.shared.link.Invitation
import anarchy.shared.link.Paired
import anarchy.shared.link.Rung
import anarchy.shared.link.Said
import anarchy.shared.link.Server
import anarchy.shared.link.TICKETS
import anarchy.shared.link.Told
import android.app.KeyguardManager
import android.content.Context
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withTimeoutOrNull
import kotlin.coroutines.resume

private const val CODE_WAIT_MS = 15_000L

object Watch {
    fun told(
        context: Context,
        notice: Notice,
    ) {
        val told = Told(notice.tag, notice.title, notice.body, notice.place, notice.approvalId)
        Paired.send(context, Paired.NOTICE, Wire.encodeToString(Told.serializer(), told).encodeToByteArray())
    }

    fun gone(
        context: Context,
        tag: String,
    ) = Paired.send(context, Paired.GONE, tag.encodeToByteArray())

    /** The watch may be asleep, with no link of its own to hear of it. */
    fun rings(
        context: Context,
        rung: Rung,
    ) = Paired.send(context, Paired.RING, Wire.encodeToString(Rung.serializer(), rung).encodeToByteArray())

    fun rangOver(
        context: Context,
        ringId: String,
    ) = Paired.send(context, Paired.RING_OVER, ringId.encodeToByteArray())

    fun moved(
        context: Context,
        server: Server,
    ) {
        val told = Invitation(server.origin, computer = server.computer, label = server.label, house = server.house)
        Paired.send(context, Paired.MOVED, Wire.encodeToString(Invitation.serializer(), told).encodeToByteArray())
    }

    /** What the watch sends, which arrives away from the screen. */
    fun heard(
        context: Context,
        path: String,
        data: ByteArray,
    ) {
        when (path) {
            Paired.ENTER -> {
                val made = invitation(context)
                val least = if (made.ticket == null) Paired.LEAST else TICKETS
                val asked = made.copy(paired = Paired.SPEAKS, pairedLeast = least)
                val invitation = Wire.encodeToString(Invitation.serializer(), asked)
                Paired.send(context, Paired.ENTRY, invitation.encodeToByteArray())
            }

            Paired.ANSWERED -> {
                Notices.cancel(context, data.decodeToString())
            }
        }
    }

    /** A code of the server for the watch: only with the phone unlocked, in the hand of who has it. */
    private fun invitation(context: Context): Invitation {
        val graph = context.graph
        val session = graph.session
        if (session == null || context.getSystemService(KeyguardManager::class.java).isDeviceLocked) return Invitation()
        val letGo = graph.hold()
        // Nothing waits for this on the screen, and the server may take a while.
        val code =
            runBlocking {
                withTimeoutOrNull(CODE_WAIT_MS) {
                    suspendCancellableCoroutine { asked ->
                        graph.tell {
                            ask(Commands.pair()) { reply ->
                                val made = reply.body["pairing"]?.let { Wire.decodeFromJsonElement(Pairing.serializer(), it) }
                                if (asked.isActive) asked.resume(made?.code)
                            }
                        }
                    }
                }
            }
        letGo()
        val server = session.server
        if (code == null) return Invitation()
        if (server.computer == null) return Invitation(server.origin, code, server.print)
        // By the name of the account only who brings a ticket may give a code.
        val token = graph.keeper.signed()?.token ?: return Invitation()
        val ticket = (graph.account?.ticket(token, server.computer) as? Said.Got)?.value ?: return Invitation()
        return Invitation(
            server.origin,
            code,
            ticket = ticket,
            computer = server.computer,
            label = server.label,
            house = server.house,
        )
    }
}
