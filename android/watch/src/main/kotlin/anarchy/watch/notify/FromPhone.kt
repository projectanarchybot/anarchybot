// What the phone tells the watch: how to come in, the notices to show and those to take off.
package anarchy.watch.notify

import anarchy.shared.link.Invitation
import anarchy.shared.link.Paired
import anarchy.shared.link.Rung
import anarchy.shared.link.Told
import anarchy.shared.link.told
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
            told(Invitation.serializer(), data)?.let(answered::tryEmit)
            return
        }
        // Signed out, the watch shows nothing of a server.
        val session = context.graph.session ?: return
        when (path) {
            Paired.MOVED -> {
                val told = told(Invitation.serializer(), data) ?: return
                val origin = told.origin ?: return
                if (told.computer != session.server.computer) return
                context.graph.movedTo(session.server.copy(origin = origin, label = told.label, house = told.house))
            }

            Paired.NOTICE -> {
                val notice = told(Told.serializer(), data) ?: return
                Notices.show(context, context.graph.words(), notice)
                if (notice.approvalId != null) Glances.asked(context, notice.tag)
            }
            Paired.RING -> {
                // A watch that is looked at rings by itself, and one on a call is not rung.
                val graph = context.graph
                if (!graph.visible && graph.live == null) {
                    told(Rung.serializer(), data)?.let { Notices.rings(context, graph.words(), it) }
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
