// The server through one WebSocket that is opened again whenever it falls. The protocol of coming
// back is that of the web (web/src/lib/server.ts): each connection says what is on screen and the
// last event seen of it, and sends again the commands that had no answer.
package anarchy.shared.link

import anarchy.shared.contract.Command
import anarchy.shared.contract.Event
import anarchy.shared.contract.Frame
import anarchy.shared.contract.Me
import anarchy.shared.contract.frameOf
import anarchy.shared.generated.Contract
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import okhttp3.Response
import okhttp3.WebSocket
import okhttp3.WebSocketListener
import okio.ByteString
import okio.ByteString.Companion.toByteString
import kotlin.math.min
import kotlin.random.Random

private const val FIRST_WAIT_MS = 300L
private const val LONGEST_WAIT_MS = 10_000L

/** While only the kept connection holds the link: trying wakes the phone, which may be in a pocket all night. */
private const val LONGEST_REST_MS = 300_000L
private const val SPREAD = 0.3
private const val STEADY_MS = 5_000L
private const val ENDED = 1008
private const val DONE = 1000

/** How the server closes on an app of a contract it no longer takes (crates/server/src/contract.rs). */
private const val APP_TOO_OLD = 4426
private const val MOST_DOUBLINGS = 10

/** The first byte of a binary frame says what the rest is (crates/server/src/talking.rs). */
private const val MICROPHONE: Byte = 1
private const val SPEECH: Byte = 2
private const val PICTURE: Byte = 3

/** The error of a command sent once whose connection fell before the answer. */
const val UNANSWERED = "unanswered"

sealed interface LinkState {
    data object Connecting : LinkState

    data object Online : LinkState

    class Offline(
        val retryAt: Long,
    ) : LinkState

    data object SignedOut : LinkState

    /** The server no longer takes this app: it has to be updated. */
    data object AppTooOld : LinkState

    /** The server is older than this app can speak with. It is tried again until it is updated. */
    data class ServerTooOld(
        /** What the person calls its computer, when they gave it a name. */
        val name: String?,
    ) : LinkState
}

/** The contract this app speaks, and the oldest one of a server it takes. A test says others. */
data class Numbers(
    val speaks: Int = Contract.SPEAKS,
    val least: Int = Contract.LEAST,
)

/** Where what the person wrote waits until the server takes it, to outlive the app. */
interface Outbox {
    fun all(): List<Command>

    fun put(command: Command)

    fun remove(command: Command)
}

/** What the link is told of and says. Every call is made in the scope of the link. */
interface Listener {
    fun link(state: LinkState)

    fun frame(frame: Frame)

    /** The sound of the call of this app: 16-bit samples of one channel at 24 kHz. */
    fun sound(samples: ByteArray) = Unit

    /** Something the person wrote got there. */
    fun taken(command: Command)

    /** The server did not take it: the screen already showed it. */
    fun refused(
        command: Command,
        reason: String,
    )
}

/** How long to wait before trying again: longer each time, and spread by `chance`, from 0 to 1. */
fun waitFor(
    failures: Int,
    resting: Boolean,
    chance: Double,
): Long {
    val longest = if (resting) LONGEST_REST_MS else LONGEST_WAIT_MS
    val usual = min(longest, FIRST_WAIT_MS shl min(failures, MOST_DOUBLINGS))
    return (usual * (1 - SPREAD * chance)).toLong()
}

/** Everything here runs in `scope`, which must run one thing at a time. */
class Link(
    private val door: Door,
    private val server: Server,
    private val scope: CoroutineScope,
    private val listener: Listener,
    private val outbox: Outbox,
    private val zone: String,
    private val now: () -> Long = System::currentTimeMillis,
    private val numbers: Numbers = Numbers(),
    private val resting: () -> Boolean = { false },
) {
    private class Waiting(
        val command: Command,
        val reply: ((Frame.Reply) -> Unit)?,
        /** Not sent again on a new connection: whoever asked looks first at how things stand. */
        val once: Boolean = false,
    )

    private var socket: WebSocket? = null
    private var welcomed: Long? = null
    private var retry: Job? = null
    private var failures = 0
    private var requests = 0L
    private var run: String? = null

    /** Why the two do not understand each other, until a greeting says that they do. */
    private var apart: LinkState? = null

    /** Who is in, when not the owner: said on each connection, and part of every workspace of it. */
    private var me: Me? = null
    private var watched: String? = null
    private var look: Command? = null
    private var project: String? = null

    /** Conversations on this app, each with the last event seen. */
    private val shown = linkedMapOf<String, Long?>()
    private val waiting = linkedMapOf<Long, Waiting>()

    /** Conversations with files on the way, and what waits so that the bots find them there. */
    private val held = mutableMapOf<String, Pair<Int, List<Command>>>()
    private var wanted = false

    init {
        outbox.all().forEach { waiting[++requests] = Waiting(it, null) }
    }

    fun start() {
        wanted = true
        if (socket == null) connect()
    }

    /** Quiet while the app is not seen. */
    fun stop() {
        wanted = false
        retry?.cancel()
        retry = null
        socket?.close(DONE, null)
        socket = null
        welcomed = null
        giveUpOnce()
    }

    /** The network is back, or the person is: no reason to keep waiting. */
    fun retryNow() {
        if (!wanted || retry == null) return
        retry?.cancel()
        retry = null
        connect()
    }

    fun tell(
        command: Command,
        once: Boolean = false,
        reply: ((Frame.Reply) -> Unit)? = null,
    ) {
        val conversationId = command.conversationId
        if (command.type == "open" && conversationId != null) shown.putIfAbsent(conversationId, null)
        if (command.key != null) outbox.put(command)
        if (command.isMessage) {
            if (command.type == "create" && conversationId != null) shown[conversationId] = null
            val files = held[conversationId]
            if (conversationId != null && files != null) {
                held[conversationId] = files.first to files.second + command
                return
            }
        }
        val request = ++requests
        waiting[request] = Waiting(command, reply, once)
        write(command.frame(request))
    }

    /** Keeps messages of a conversation waiting until what is given back is called. */
    fun hold(conversationId: String): () -> Unit {
        val (files, commands) = held[conversationId] ?: (0 to emptyList())
        held[conversationId] = files + 1 to commands
        return {
            val (left, waited) = held.getValue(conversationId)
            if (left > 1) {
                held[conversationId] = left - 1 to waited
            } else {
                held.remove(conversationId)
                waited.forEach { tell(it) }
            }
        }
    }

    fun watching(conversationId: String?) {
        watched = conversationId
        writeWatched()
    }

    private fun writeWatched() =
        write(
            buildJsonObject {
                put("type", "watching")
                watched?.let { put("conversationId", it) }
                put("request", ++requests)
            }.toString(),
        )

    /** Said again on each connection: the server forgets it with the one before. */
    fun device(said: Command) {
        look = said
        writeLook()
    }

    private fun writeLook() {
        look?.let { write(it.frame(++requests)) }
    }

    /** What the microphone of a call took: dropped while there is no connection. */
    fun microphone(samples: ByteArray) = binary(MICROPHONE, samples)

    /** What the camera of a call sees: nothing ends the showing. */
    fun picture(jpeg: ByteArray) = binary(PICTURE, jpeg)

    private fun binary(
        kind: Byte,
        rest: ByteArray,
    ) {
        if (welcomed != null) socket?.send(byteArrayOf(kind, *rest).toByteString())
    }

    /** Nothing goes before the server said that it understands this app. */
    private fun write(frame: String) {
        if (welcomed != null) socket?.send(frame)
    }

    private fun say(state: LinkState) = listener.link(apart ?: state)

    private fun connect() {
        say(LinkState.Connecting)
        val request = door.request(server, "/live").build()
        socket =
            door.client.newWebSocket(
                request,
                object : WebSocketListener() {
                    override fun onOpen(
                        webSocket: WebSocket,
                        response: Response,
                    ) = on(webSocket) { opened() }

                    override fun onMessage(
                        webSocket: WebSocket,
                        text: String,
                    ) = on(webSocket) { frameOf(text)?.let(::receive) }

                    override fun onMessage(
                        webSocket: WebSocket,
                        bytes: ByteString,
                    ) {
                        if (bytes.size > 0 && bytes[0] == SPEECH) on(webSocket) { listener.sound(bytes.substring(1).toByteArray()) }
                    }

                    override fun onClosing(
                        webSocket: WebSocket,
                        code: Int,
                        reason: String,
                    ) {
                        webSocket.close(DONE, null)
                        on(webSocket) { fell(code) }
                    }

                    override fun onFailure(
                        webSocket: WebSocket,
                        t: Throwable,
                        response: Response?,
                    ) = on(webSocket) { fell(null) }
                },
            )
    }

    /** What an abandoned socket says is not heard. */
    private fun on(
        from: WebSocket,
        deed: () -> Unit,
    ) {
        scope.launch { if (from === socket) deed() }
    }

    private fun opened() {
        val seen =
            shown.map { (id, seq) ->
                buildJsonObject {
                    put("id", id)
                    seq?.let { put("seq", it) }
                }
            }
        socket?.send(
            buildJsonObject {
                put("type", "start")
                run?.let { put("run", it) }
                project?.let { put("projectId", it) }
                put("zone", zone)
                put("contract", numbers.speaks)
                put("least", numbers.least)
                put("open", JsonArray(seen))
            }.toString(),
        )
    }

    /** What was written while the server had not yet spoken goes to it now. */
    private fun greeted() {
        welcomed = now()
        listener.link(LinkState.Online)
        if (watched != null) writeWatched()
        writeLook()
        waiting.forEach { (request, one) -> write(one.command.frame(request)) }
    }

    /**
     * Whether the two understand each other. When they do not, the connection is let go of and what
     * waits is kept: an app too old waits to be updated, a server too old is tried again.
     */
    private fun understood(frame: Frame.Welcome): Boolean {
        val why =
            when {
                frame.least > numbers.speaks -> LinkState.AppTooOld
                frame.contract < numbers.least -> LinkState.ServerTooOld(frame.name)
                else -> null
            }
        apart = why
        if (why == null) return true
        socket?.close(DONE, null)
        socket = null
        giveUpOnce()
        if (why == LinkState.AppTooOld) wanted = false else later()
        listener.link(why)
        return false
    }

    private fun receive(frame: Frame) {
        when (frame) {
            is Frame.Welcome -> {
                if (!understood(frame)) return
                // Another run of the server counts from the start again.
                if (frame.run != run) shown.keys.toList().forEach { shown[it] = null }
                run = frame.run
                me = frame.me
                greeted()
            }
            is Frame.Reply -> settle(frame)
            is Frame.Teams -> project = frame.workspace.project?.id
            is Frame.Change ->
                if (frame.event is Event.Removed) {
                    shown.remove(frame.conversationId)
                } else if (frame.seq != null) {
                    shown[frame.conversationId] = frame.seq
                }
            is Frame.Look, is Frame.Ring, is Frame.Call, is Frame.Phoned, is Frame.Order, is Frame.Backdrop -> Unit
        }
        when (frame) {
            is Frame.Reply -> Unit
            is Frame.Teams -> listener.frame(Frame.Teams(frame.workspace.copy(me = me)))
            else -> listener.frame(frame)
        }
    }

    private fun settle(reply: Frame.Reply) {
        val one = waiting.remove(reply.request) ?: return
        if (one.command.key != null) outbox.remove(one.command)
        if (reply.error == null && one.command.key != null) listener.taken(one.command)
        if (reply.error != null && one.reply == null) {
            val id = one.command.conversationId
            if (id != null && one.command.type == "create") shown.remove(id)
            listener.refused(one.command, reply.reason)
        }
        one.reply?.invoke(reply)
    }

    /** A refused connection does not say why, so the server is asked whether the app may come in at all. */
    private fun fell(code: Int?) {
        socket = null
        val steady = welcomed?.let { now() - it >= STEADY_MS } == true
        val wasIn = welcomed != null
        welcomed = null
        giveUpOnce()
        if (!wanted) return
        if (code == APP_TOO_OLD) {
            apart = LinkState.AppTooOld
            wanted = false
            listener.link(LinkState.AppTooOld)
            return
        }
        if (steady) failures = 0
        scope.launch {
            if ((!wasIn || code == ENDED) && withContext(Dispatchers.IO) { door.lockedOut(server) }) {
                wanted = false
                listener.link(LinkState.SignedOut)
            } else {
                later()
            }
        }
    }

    /** What is sent only once and had no answer is answered here as not having got there. */
    private fun giveUpOnce() {
        val lost = waiting.filterValues { it.once }
        lost.forEach { (request, one) ->
            waiting.remove(request)
            one.reply?.invoke(Frame.Reply(request, UNANSWERED, UNANSWERED, JsonObject(emptyMap())))
        }
    }

    private fun later() {
        if (!wanted || socket != null || retry != null) return
        val wait = waitFor(failures, resting(), Random.nextDouble())
        failures++
        say(LinkState.Offline(now() + wait))
        retry =
            scope.launch {
                delay(wait)
                retry = null
                connect()
            }
    }
}
