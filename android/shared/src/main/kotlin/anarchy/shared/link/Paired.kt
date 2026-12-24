// What the phone and the watch tell each other, through the system that pairs them. Both are the
// same app, signed with the same key, which is what lets them talk.
package anarchy.shared.link

import anarchy.shared.contract.Ringing
import android.content.Context
import com.google.android.gms.wearable.Wearable
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.asExecutor
import kotlinx.serialization.Serializable

object Paired {
    /** From the watch: asks to be brought in. */
    const val ENTER = "/anarchy/enter"

    /** To the watch: an [Invitation]. */
    const val ENTRY = "/anarchy/entry"

    /** To the watch: a [Told] to show. */
    const val NOTICE = "/anarchy/notice"

    /** To the watch: the tag of a notice the phone took off. */
    const val GONE = "/anarchy/gone"

    /** From the watch: the tag of a notice answered on it. */
    const val ANSWERED = "/anarchy/answered"

    /** To the watch: a [Rung], a call that rings on the phone. */
    const val RING = "/anarchy/ring"

    /** To the watch: the id of a ring that stopped, taken, refused or too late. */
    const val RING_OVER = "/anarchy/ring-over"

    // Away from the caller, which may be the thread that takes what the server says, and one at a
    // time so that what was told first is heard first.
    private val apart = Dispatchers.IO.limitedParallelism(1).asExecutor()

    /** To every device paired with this one; who has no app of ours hears nothing. */
    fun send(
        context: Context,
        path: String,
        data: ByteArray = ByteArray(0),
        failed: () -> Unit = {},
    ) = apart.execute {
        val messages = Wearable.getMessageClient(context)
        Wearable
            .getNodeClient(context)
            .connectedNodes
            .addOnSuccessListener { nodes ->
                if (nodes.isEmpty()) failed()
                nodes.forEach { messages.sendMessage(it.id, path, data).addOnFailureListener { failed() } }
            }.addOnFailureListener { failed() }
    }
}

/** How to come in, or nothing of it when the phone could not ask the server for a code. */
@Serializable
data class Invitation(
    val origin: String? = null,
    val code: String? = null,
    val print: String? = null,
)

/** A call that rings: who calls, and by what name. */
@Serializable
data class Rung(
    val ringing: Ringing,
    val name: String,
)

/** A notice of the phone, for the watch to show as its own. */
@Serializable
data class Told(
    val tag: String,
    val title: String,
    val body: String,
    val place: String = "#/",
    val approvalId: String? = null,
)
