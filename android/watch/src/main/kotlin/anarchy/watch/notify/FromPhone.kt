// What the phone tells the watch: how to come in, the notices to show and those to take off.
package anarchy.watch.notify

import anarchy.shared.contract.Wire
import anarchy.shared.link.Invitation
import anarchy.shared.link.Paired
import anarchy.shared.link.Rung
import anarchy.shared.link.Told
import anarchy.watch.glance.Glances
import anarchy.watch.graph
import android.content.Context
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.SharedFlow

object FromPhone {
    private val answered = MutableSharedFlow<Invitation>(extraBufferCapacity = 1)

    /** What the phone answered to who asked to come in. */
    val invitations: SharedFlow<Invitation> = answered

    fun heard(
        context: Context,
        path: String,
        data: ByteArray,
    ) {
        val words = data.decodeToString()
        if (path == Paired.ENTRY) {
            answered.tryEmit(Wire.decodeFromString(Invitation.serializer(), words))
            return
        }
        // Signed out, the watch shows nothing of a server.
        if (context.graph.session == null) return
        when (path) {
            Paired.NOTICE -> {
                val told = Wire.decodeFromString(Told.serializer(), words)
                Notices.show(context, context.graph.words(), told)
                if (told.approvalId != null) Glances.asked(context, told.tag)
            }
            Paired.RING -> {
                // A watch that is looked at rings by itself, and one on a call is not rung.
                val graph = context.graph
                if (!graph.visible && graph.live == null) {
                    Notices.rings(context, graph.words(), Wire.decodeFromString(Rung.serializer(), words))
                }
            }
            Paired.RING_OVER -> Notices.rang(context)
            Paired.GONE -> {
                Notices.cancel(context, words)
                Glances.answered(context, words)
            }
        }
    }
}
