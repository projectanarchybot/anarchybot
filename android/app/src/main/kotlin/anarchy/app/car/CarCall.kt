// The call with a bot, and the meeting with the team, started from the car: the call of the app
// (call/LiveCall.kt), held up by a notice alone. The car shows it and hangs it up as any call.
package anarchy.app.car

import anarchy.app.call.From
import anarchy.app.call.LiveCall
import anarchy.app.call.Standing
import anarchy.app.graph
import anarchy.app.notify.Notices
import android.Manifest
import android.content.Context
import android.os.Build

/** What a call needs: the microphone, and since Android 13 the notice the system asks of every call. */
val CALL_PERMISSIONS =
    listOfNotNull(
        Manifest.permission.RECORD_AUDIO,
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) Manifest.permission.POST_NOTIFICATIONS else null,
    )

object CarCall {
    /** Whether the call was started: not without the microphone and the notice the system asks for. */
    fun start(
        context: Context,
        conversationId: String,
        name: String,
        failed: () -> Unit,
    ): Boolean {
        if (!Notices.allowed(context)) return false
        val conversations =
            context.graph.session
                ?.state
                ?.value
                ?.workspace
                ?.conversations
        val agentId =
            conversations
                ?.find { it.id == conversationId }
                ?.agentIds
                ?.firstOrNull()
                .orEmpty()
        return LiveCall.start(context, conversationId, agentId, name, From.New, Notice, failed = failed)
    }

    private object Notice : Standing {
        override fun up(call: LiveCall) = Notices.calling(call.context, call.context.graph.words(), call.name)

        override fun down(call: LiveCall) = Notices.hungUp(call.context)
    }
}
