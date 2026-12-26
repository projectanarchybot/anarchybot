// What the phone and the watch tell each other, through the system that pairs them. Both are the
// same app, signed with the same key, which is what lets them talk.
package anarchy.shared.link

import anarchy.shared.contract.Ringing
import anarchy.shared.contract.Wire
import android.content.Context
import com.google.android.gms.wearable.Wearable
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.asExecutor
import kotlinx.serialization.KSerializer
import kotlinx.serialization.Serializable

object Paired {
    /**
     * The number of what phone and watch tell each other, and the oldest of the other one that is
     * still understood: kept one behind, so that the two need not be updated together.
     */
    const val SPEAKS = 2
    const val LEAST = 1

    /** From the watch: asks to be brought in. */
    const val ENTER = "/anarchy/enter"

    /** To the watch: an [Invitation] with no code, of where its server answers from now on. */
    const val MOVED = "/anarchy/moved"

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
    /** The numbers of the phone. A phone that says none is one from before there were any. */
    val paired: Int = 1,
    val pairedLeast: Int = 1,
    /** Of a server that came through the account: the ticket that opens its door, good once. */
    val ticket: String? = null,
    val computer: Long? = null,
    val label: String = "",
    val house: String? = null,
)

/** The number of a watch that can use a ticket. */
const val TICKETS = 2

/** The server an invitation is about, before the watch is in it. */
fun Invitation.server(origin: String) = Server(origin, "", print, computer, label, house)

/** Which of the two has to be updated before they can tell each other anything. */
enum class Behind { Watch, Phone }

fun Invitation.behind(
    speaks: Int = Paired.SPEAKS,
    least: Int = Paired.LEAST,
): Behind? =
    when {
        pairedLeast > speaks -> Behind.Watch
        paired < least -> Behind.Phone
        else -> null
    }

/** What the other one told, or nothing when it is not what this one reads. */
fun <T> told(
    serializer: KSerializer<T>,
    data: ByteArray,
): T? = runCatching { Wire.decodeFromString(serializer, data.decodeToString()) }.getOrNull()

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
