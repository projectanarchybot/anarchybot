// The app in one server: the link, what it knows of the team and what it keeps. The phone, and later the watch and
// the car, only read `state` and call these.
package anarchy.shared.state

import anarchy.shared.contract.CallNews
import anarchy.shared.contract.Command
import anarchy.shared.contract.Commands
import anarchy.shared.contract.Conversation
import anarchy.shared.contract.Event
import anarchy.shared.contract.Frame
import anarchy.shared.contract.Heard
import anarchy.shared.contract.Home
import anarchy.shared.contract.Listening
import anarchy.shared.contract.Message
import anarchy.shared.contract.Older
import anarchy.shared.contract.Wire
import anarchy.shared.link.Door
import anarchy.shared.link.Link
import anarchy.shared.link.LinkState
import anarchy.shared.link.Listener
import anarchy.shared.link.Server
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonObject
import okhttp3.Call
import okhttp3.RequestBody
import java.util.UUID

/** Writing what streams at every word would cost more than the words. */
private const val KEEP_AFTER_MS = 1_000L
private const val SENT = 201
private const val KEPT_ALREADY = 200

fun newId(): String = UUID.randomUUID().toString().replace("-", "")

/** What takes the frames of the call of this app. */
interface CallListener {
    fun news(news: CallNews)

    fun sound(samples: ByteArray)
}

/** `scope` must run one thing at a time, and everything is called in it. */
class Session(
    private val door: Door,
    val server: Server,
    private val store: Store,
    private val scope: CoroutineScope,
    zone: String,
    private val clock: () -> Long = System::currentTimeMillis,
) {
    private val mutable = MutableStateFlow(TeamState())
    val state: StateFlow<TeamState> = mutable.asStateFlow()

    /** A look the server asks this device to take, `theme` or `language` and its value. */
    var onLook: (String, String) -> Unit = { _, _ -> }

    /** Who hears the call of this app, while there is one. */
    var call: CallListener? = null

    private var keeping: Job? = null
    private var kept = TeamState()

    private val link =
        Link(
            door,
            server,
            scope,
            object : Listener {
                override fun link(state: LinkState) {
                    mutable.update { it.copy(link = state) }
                    if (state == LinkState.Online) askHome()
                }

                override fun frame(frame: Frame) = take(frame)

                override fun sound(samples: ByteArray) {
                    call?.sound(samples)
                }

                override fun taken(command: Command) {
                    val id = command.messageId() ?: return
                    mutable.update { it.copy(queued = it.queued - id) }
                }

                override fun refused(
                    command: Command,
                    reason: String,
                ) = giveBack(command, reason)
            },
            store,
            zone,
            clock,
        )

    init {
        val loaded = store.load()
        val waiting = store.all()
        kept =
            TeamState(
                workspace = loaded.workspace,
                home = loaded.home,
                conversations = loaded.conversations.associateBy { it.id },
                queued = waiting.mapNotNull { it.messageId() }.toSet(),
            )
        mutable.value = kept
    }

    fun start() = link.start()

    fun stop() {
        link.stop()
        keepNow()
    }

    fun retryNow() = link.retryNow()

    fun open(conversationId: String) = link.tell(Commands.open(conversationId))

    fun watching(conversationId: String?) = link.watching(conversationId)

    fun ask(
        command: Command,
        done: (Frame.Reply) -> Unit,
    ) = link.tell(command, done)

    /** Writes down what was recorded; with a conversation it is kept there as the voice of `messageId`. */
    suspend fun hear(
        recording: ByteArray,
        conversationId: String? = null,
        messageId: String? = null,
    ): Heard? =
        withContext(Dispatchers.IO) {
            door.hear(server, recording, conversationId, messageId)?.let {
                runCatching { Wire.decodeFromString(Heard.serializer(), it) }.getOrNull()
            }
        }

    /** A sound of the server, at `path`. */
    fun sound(path: String): Call = door.fetch(server, path)

    fun send(
        conversationId: String,
        text: String,
        steer: String? = null,
        driving: Boolean = false,
    ) {
        val id = newId()
        show(conversationId) { it.said(Message(id = id, at = clock(), text = text)) }
        mutable.update { it.copy(queued = it.queued + id, refused = it.refused - conversationId) }
        link.tell(
            if (steer == null) Commands.send(conversationId, id, text, driving) else Commands.steer(conversationId, steer, id, text),
        )
    }

    /** A new conversation with these bots, and its first message. */
    fun create(
        agentIds: List<String>,
        text: String,
        conversationId: String = newId(),
        driving: Boolean = false,
    ): String {
        val id = newId()
        val begun =
            Conversation(
                id = conversationId,
                title = text.lineSequence().first().take(TITLE),
                agentIds = agentIds,
                messages = listOf(Message(id = id, at = clock(), text = text)),
            )
        mutable.update { it.copy(conversations = it.conversations + (conversationId to begun), queued = it.queued + id) }
        link.tell(Commands.create(conversationId, agentIds, id, text, driving))
        return conversationId
    }

    fun stop(
        conversationId: String,
        agentId: String,
    ) = link.tell(Commands.stop(conversationId, agentId))

    fun resume(
        conversationId: String,
        agentId: String,
    ) = link.tell(Commands.resume(conversationId, agentId))

    /** Says yes or no. `done` is told why it was not taken, or nothing when it was. */
    fun answer(
        approvalId: String,
        answer: String,
        done: (String?) -> Unit = {},
    ) = link.tell(Commands.answer(approvalId, answer)) { reply -> done(reply.error?.let { reply.reason }) }

    /** A yes or a no said. `done` is told what became of it: `allowed`, `refused`, `needsTouch` or `unsure`. */
    fun answerSaid(
        approvalId: String,
        said: String,
        language: String,
        done: (String?) -> Unit,
    ) = link.tell(Commands.answerSaid(approvalId, said, language)) { reply ->
        done((reply.body["said"] as? JsonPrimitive)?.content)
    }

    fun markRead(conversationId: String) = link.tell(Commands.markRead(conversationId)) {}

    fun listening(
        language: String,
        done: (Listening?) -> Unit,
    ) = link.tell(Commands.listening(language)) { reply ->
        done(reply.body["listening"]?.let { Wire.decodeFromJsonElement(Listening.serializer(), it) })
    }

    /** Calls the bot of a conversation, or joins the meeting of its group. */
    fun callStart(
        conversationId: String,
        language: String,
        done: (String?) -> Unit,
    ) = link.tell(Commands.callStart(conversationId, language)) { reply ->
        done((reply.body["callId"] as? JsonPrimitive)?.content)
    }

    fun callBack(
        callId: String,
        done: (String?) -> Unit,
    ) = link.tell(Commands.callBack(callId)) { reply -> done(reply.error) }

    fun callHangUp(callId: String) = link.tell(Commands.callHangUp(callId)) {}

    fun callPlayed(
        callId: String,
        sentence: Int,
        done: Boolean,
    ) = link.tell(Commands.callPlayed(callId, sentence, done)) {}

    fun microphone(samples: ByteArray) = link.microphone(samples)

    fun addBot(
        name: String,
        does: String,
        shape: String,
        color: String,
        done: (String?) -> Unit,
    ) = link.tell(Commands.addBot(newId(), name, does, shape, color)) { reply -> done(reply.error?.let { reply.reason }) }

    fun loadOlder(conversationId: String) {
        val first =
            state.value.conversations[conversationId]
                ?.messages
                ?.firstOrNull() ?: return
        link.tell(Commands.older(conversationId, first.id)) { reply ->
            val older = reply.body["older"]?.let { Wire.decodeFromJsonElement(Older.serializer(), it.jsonObject) }
            if (older != null) {
                show(conversationId) { it.copy(messages = older.messages + it.messages, hasOlder = older.hasOlder) }
            }
        }
    }

    fun askHome(): Unit =
        link.tell(Commands.home()) { reply ->
            val home = reply.body["home"]?.let { Wire.decodeFromJsonElement(Home.serializer(), it) }
            if (home != null) {
                mutable.update { it.copy(home = home) }
                keepSoon()
            }
        }

    /** The key of this server, which some deliverers ask for to take its messages. */
    fun pushKey(done: (String?) -> Unit): Unit =
        link.tell(Commands.settings()) { reply ->
            val notices = (reply.body["settings"] as? JsonObject)?.get("notices") as? JsonObject
            done((notices?.get("pushKey") as? JsonPrimitive)?.content)
        }

    fun subscribe(
        endpoint: String,
        p256dh: String,
        auth: String,
        language: String,
        done: () -> Unit = {},
    ) = link.tell(Commands.subscribe(endpoint, p256dh, auth, language)) { done() }

    fun unsubscribe() = link.tell(Commands.unsubscribe()) {}

    /** Messages of the conversation wait until the files are there. */
    fun attach(
        conversationId: String,
        files: List<Pair<String, RequestBody>>,
    ) {
        files.forEach { (name, body) ->
            val release = link.hold(conversationId)
            val one = Sending(conversationId, name)
            mutable.update { it.copy(sending = it.sending + one) }
            scope.launch {
                val status = withContext(Dispatchers.IO) { door.upload(server, conversationId, name, body) }
                val failed = if (status == SENT || status == KEPT_ALREADY) null else status?.toString() ?: "offline"
                mutable.update { state ->
                    val others = state.sending - one
                    state.copy(sending = if (failed == null) others else others + one.copy(failed = failed))
                }
                release()
            }
        }
    }

    fun forgetSending(sending: Sending) = mutable.update { it.copy(sending = it.sending - sending) }

    private fun take(frame: Frame) {
        when (frame) {
            is Frame.Teams -> {
                mutable.update { it.copy(workspace = frame.workspace) }
                keepSoon()
            }
            is Frame.Change -> {
                val before = state.value.conversations[frame.conversationId]
                val after =
                    if (frame.event is Event.Whole) frame.event.conversation else before?.after(frame.event)
                mutable.update {
                    val all = it.conversations
                    it.copy(
                        conversations =
                            when {
                                after != null -> all + (frame.conversationId to after)
                                frame.event == Event.Removed -> all - frame.conversationId
                                else -> all
                            },
                    )
                }
                keepSoon()
            }
            is Frame.Look -> onLook(frame.setting, frame.value)
            is Frame.Call -> call?.news(frame.news)
            else -> Unit
        }
    }

    private fun show(
        conversationId: String,
        how: (Conversation) -> Conversation,
    ) {
        mutable.update {
            val one = it.conversations[conversationId] ?: return@update it
            it.copy(conversations = it.conversations + (conversationId to how(one)))
        }
        keepSoon()
    }

    private fun giveBack(
        command: Command,
        reason: String,
    ) {
        val id = command.conversationId ?: return
        val messageId = command.messageId() ?: return
        val text = command.messageText().orEmpty()
        mutable.update {
            val one = it.conversations[id]
            val without = one?.copy(messages = one.messages.filterNot { message -> message.id == messageId })
            val gone = command.type == "create"
            it.copy(
                conversations =
                    when {
                        gone -> it.conversations - id
                        without != null -> it.conversations + (id to without)
                        else -> it.conversations
                    },
                queued = it.queued - messageId,
                refused = it.refused + (id to (reason to text)),
            )
        }
    }

    private fun keepSoon() {
        if (keeping?.isActive == true) return
        keeping =
            scope.launch {
                delay(KEEP_AFTER_MS)
                keepNow()
            }
    }

    /** A conversation the workspace does not list keeps nothing, and is never written to the device. */
    private fun keepNow() {
        keeping?.cancel()
        val now = state.value
        val workspace = now.workspace ?: return
        val listed = workspace.conversations.map { it.id }.toSet()
        if (workspace !== kept.workspace) {
            store.keep(workspace)
            store.keepOnly(listed)
        }
        now.home?.takeIf { it !== kept.home }?.let(store::keep)
        now.conversations.values
            .filter { it.id in listed && it !== kept.conversations[it.id] }
            .forEach(store::keep)
        kept = now
    }

    private companion object {
        const val TITLE = 60
    }
}
