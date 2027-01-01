// The app in one server: the link, what it knows of the team and what it keeps. The phone, and later the watch and
// the car, only read `state` and call these.
package anarchy.shared.state

import anarchy.shared.contract.AlarmAsk
import anarchy.shared.contract.Arrangement
import anarchy.shared.contract.BACKGROUND
import anarchy.shared.contract.CallNews
import anarchy.shared.contract.Command
import anarchy.shared.contract.Commands
import anarchy.shared.contract.Conversation
import anarchy.shared.contract.Event
import anarchy.shared.contract.Frame
import anarchy.shared.contract.Heard
import anarchy.shared.contract.Home
import anarchy.shared.contract.Item
import anarchy.shared.contract.Listening
import anarchy.shared.contract.Message
import anarchy.shared.contract.Older
import anarchy.shared.contract.PAGE_OF_THINGS
import anarchy.shared.contract.PageCommands
import anarchy.shared.contract.Phone
import anarchy.shared.contract.Quote
import anarchy.shared.contract.Wire
import anarchy.shared.link.Door
import anarchy.shared.link.Link
import anarchy.shared.link.LinkState
import anarchy.shared.link.Listener
import anarchy.shared.link.Numbers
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
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import okhttp3.Call
import okhttp3.RequestBody
import java.io.File
import java.util.UUID

/** Writing what streams at every word would cost more than the words. */
private const val KEEP_AFTER_MS = 1_000L
private const val SENT = 201
private const val KEPT_ALREADY = 200
private const val TAKEN = 204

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
    numbers: Numbers = Numbers(),
    resting: () -> Boolean = { false },
) {
    private val mutable = MutableStateFlow(TeamState())
    val state: StateFlow<TeamState> = mutable.asStateFlow()

    /** The way to the server in its own network, when it came through the account. */
    val near get() = door.near

    /** A look the server asks this device to take, `theme` or `language` and its value. */
    var onLook: (String, String) -> Unit = { _, _ -> }

    /** An ask about the alarms of this device, which only the app of a phone answers. */
    var onAlarm: (AlarmAsk) -> Unit = {}

    /** Who hears the call of this app, while there is one. */
    var call: CallListener? = null

    private var keeping: Job? = null
    private var kept = TeamState()

    /** The pages being read, each with what was asked again meanwhile. */
    private val asking = mutableMapOf<String, Question?>()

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
                    val id = command.messageId()
                    if (id != null) {
                        mutable.update { it.copy(queued = it.queued - id) }
                        return
                    }
                    mutable.update { state ->
                        state.copy(writes = state.writes.map { if (it.command.key == command.key) it.copy(taken = true) else it })
                    }
                    // Nothing says by itself that these changed.
                    if (command.type == "lineUp") read(Questions.line)
                    if (command.type == "keepRoutines") askHome()
                }

                override fun refused(
                    command: Command,
                    reason: String,
                ) = giveBack(command, reason)
            },
            store,
            zone,
            clock,
            numbers,
            resting,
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
                order = loaded.order ?: Arrangement(),
                read = loaded.read,
                writes = waiting.filter { it.messageId() == null }.map { Write(it) },
            )
        mutable.value = kept
    }

    fun start() = link.start()

    fun stop() {
        link.stop()
        keepNow()
    }

    fun retryNow() = link.retryNow()

    /** Something whose answer the screen waits for, and nothing keeps. */
    fun ask(
        command: Command,
        done: (Frame.Reply) -> Unit = {},
    ) = link.tell(command, reply = done)

    /** Sent on this connection only: without an answer, `done` is told `UNANSWERED`. */
    fun askOnce(
        command: Command,
        done: (Frame.Reply) -> Unit,
    ) = link.tell(command, once = true, reply = done)

    fun open(conversationId: String) = link.tell(Commands.open(conversationId))

    fun watching(conversationId: String?) = link.watching(conversationId)

    fun device(
        theme: String,
        language: String,
    ) = link.device(Commands.device(theme, language))

    /** Asks what a page shows. What was kept of it shows meanwhile, and stays without network. */
    fun read(question: Question) {
        if (question.name in asking) {
            asking[question.name] = question
            return
        }
        asking[question.name] = null
        val shows = SHOWS[question.field].orEmpty()
        // What was taken before it was asked is in the answer.
        page(question, emptyList(), state.value.writes.filter { it.taken && it.command.type in shows })
    }

    private fun page(
        question: Question,
        before: List<JsonElement>,
        settled: List<Write>,
    ): Unit =
        link.tell(question.command(before.size / PAGE_OF_THINGS)) { reply ->
            val value = reply.body[question.field]
            val all = if (question.paged && value is JsonArray) before + value else null
            if (all != null && all.size > before.size && all.size % PAGE_OF_THINGS == 0) {
                page(question, all, settled)
            } else {
                val whole = all?.let(::JsonArray) ?: value
                if (whole != null && whole !is JsonNull) {
                    mutable.update { it.copy(read = it.read + (question.name to whole), writes = it.writes - settled.toSet()) }
                    keepSoon()
                }
                asking.remove(question.name)?.let(::read)
            }
        }

    /** Something the person writes that is not a message: it shows at once and waits for the network. */
    fun write(command: Command) {
        val kept = command.keptAs(newId())
        mutable.update { it.copy(writes = it.writes + Write(kept), denied = null) }
        link.tell(kept)
    }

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

    /**
     * Where the person signs in to a service, asked as the one who is in: the browser that goes there
     * has no session, and nothing of this stays on the device.
     */
    suspend fun signInPage(path: String): String? = withContext(Dispatchers.IO) { door.signInPage(server, path) }

    /** A sound or a picture of the server, at `path`. */
    fun fetch(path: String): Call = door.fetch(server, path)

    suspend fun appOffer(): String? = withContext(Dispatchers.IO) { door.appOffer(server) }

    fun appFile(): Call = door.appFile(server)

    suspend fun askUpdate(): Int? = withContext(Dispatchers.IO) { door.askUpdate(server) }

    fun openProject(projectId: String) = link.tell(Commands.project(projectId))

    fun forgetDenied() = mutable.update { it.copy(denied = null) }

    fun send(
        conversationId: String,
        text: String,
        steer: String? = null,
        id: String = newId(),
        driving: Boolean = false,
        quotes: List<Quote> = emptyList(),
    ) {
        show(conversationId) { it.said(mine(id, text, quotes)) }
        mutable.update { it.copy(queued = it.queued + id, refused = it.refused - conversationId) }
        link.tell(
            if (steer == null) {
                Commands.send(conversationId, id, text, driving, quotes)
            } else {
                Commands.steer(conversationId, steer, id, text, quotes)
            },
        )
    }

    /** A new conversation with these bots and its first message, kept in a folder and with files if asked. */
    fun create(
        agentIds: List<String>,
        text: String,
        conversationId: String = newId(),
        folderId: String? = null,
        files: List<Pair<String, RequestBody>> = emptyList(),
        id: String = newId(),
        driving: Boolean = false,
    ): String {
        // The message waits until the files are there.
        attach(conversationId, files)
        val begun =
            Conversation(
                id = conversationId,
                title = text.lineSequence().first().take(TITLE),
                agentIds = agentIds,
                messages = listOf(mine(id, text)),
            )
        mutable.update { it.copy(conversations = it.conversations + (conversationId to begun), queued = it.queued + id) }
        link.tell(Commands.create(conversationId, agentIds, id, text, folderId, driving))
        return conversationId
    }

    /** A message as it shows before the server says it. */
    private fun mine(
        id: String,
        text: String,
        quotes: List<Quote> = emptyList(),
    ) = Message(id = id, at = clock(), text = text, by = state.value.me.takeIf { it != OWNER }, quotes = quotes)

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
        text: String? = null,
        way: Int? = null,
        done: (String?) -> Unit = {},
    ) = link.tell(Commands.answer(approvalId, answer, text, way)) { reply -> done(reply.error?.let { reply.reason }) }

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

    fun microphone(samples: ByteArray) = link.microphone(samples)

    /** What the camera of a call sees, a JPEG; nothing ends the showing. */
    fun picture(jpeg: ByteArray) = link.picture(jpeg)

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
                mutable.update { state ->
                    state.copy(home = home, writes = state.writes.filterNot { it.taken && it.command.type == "keepRoutines" })
                }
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
                val failed = why(status)
                mutable.update { state ->
                    val others = state.sending - one
                    state.copy(sending = if (failed == null) others else others + one.copy(failed = failed))
                }
                release()
            }
        }
    }

    /** Keeps a file as a document of the person, in `folder` if one. Nothing when it is kept, else why not. */
    suspend fun keepDocument(
        name: String,
        body: RequestBody,
        folder: String? = null,
    ): String? {
        val kept = withContext(Dispatchers.IO) { door.keepDocument(server, name, body) }
        val id = kept?.second?.let { runCatching { Wire.decodeFromString(Item.serializer(), it).id }.getOrNull() }
        if (folder != null && id != null) write(PageCommands.moveFile(id, folder))
        return why(kept?.first)
    }

    /** Keeps a file of a skill that comes with a bot. Its id there, nothing when it was not taken. */
    suspend fun keepSkillFile(
        name: String,
        body: RequestBody,
    ): String? =
        withContext(Dispatchers.IO) { door.keepSkillFile(server, name, body) }
            ?.takeIf { why(it.first) == null }
            ?.let { (_, said) -> idIn(said) }

    private fun idIn(said: String): String? {
        val kept = runCatching { Wire.parseToJsonElement(said).jsonObject }.getOrNull()
        return kept?.get("id")?.jsonPrimitive?.content
    }

    /** Keeps the photo of the person for the background. Whether the server took it. */
    suspend fun keepBackground(
        photo: ByteArray,
        color: String,
    ): Boolean = withContext(Dispatchers.IO) { door.keepBackground(server, photo, color) == TAKEN }

    /** Brings what a path of the server serves into a file of the phone. */
    suspend fun download(
        path: String,
        into: File,
    ): Boolean = withContext(Dispatchers.IO) { door.download(server, path, into) }

    /** What a status of an upload says went wrong. */
    private fun why(status: Int?): String? = if (status == SENT || status == KEPT_ALREADY) null else status?.toString() ?: "offline"

    fun forgetSending(sending: Sending) = mutable.update { it.copy(sending = it.sending - sending) }

    private fun take(frame: Frame) {
        when (frame) {
            is Frame.Teams -> {
                mutable.update { it.copy(workspace = frame.workspace) }
                keepSoon()
            }
            is Frame.Change -> {
                // What is offered to one person is nothing to the others.
                if (frame.event is Event.Offered && frame.event.personId != state.value.me) return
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
            is Frame.Order -> {
                // What was done to the order is in this one.
                mutable.update { state ->
                    state.copy(order = frame.order, writes = state.writes.filterNot { it.taken && it.command.type in ORDER_WRITES })
                }
                keepSoon()
            }
            // Kept as what a page reads is, so that the next opening draws it at once.
            is Frame.Backdrop -> {
                mutable.update { it.copy(read = it.read + (BACKGROUND to frame.background)) }
                keepSoon()
            }
            is Frame.Look -> onLook(frame.setting, frame.value)
            is Frame.Ring -> onAlarm(frame.ask)
            is Frame.Call -> call?.news(frame.news)
            is Frame.Phoned -> mutable.update { it.copy(phone = frame.phone) }
            // The server says the calls again where there are any.
            is Frame.Welcome ->
                mutable.update { it.copy(phone = Phone(), serverVersion = frame.version) }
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
        val messageId = command.messageId() ?: return deny(command, reason)
        val id = command.conversationId ?: return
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

    /** A write sent twice, when the answer to the first was lost, is refused for what it already did. */
    private fun deny(
        command: Command,
        reason: String,
    ) {
        val key = command.key ?: return
        val made = ((command.fields["item"] as? JsonObject)?.get("version") as? JsonPrimitive)?.content == "0"
        val done = (made && reason == "changed") || (command.type == "removeItem" && reason == "missing")
        mutable.update { state ->
            state.copy(writes = state.writes.filterNot { it.command.key == key }, denied = if (done) null else reason)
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
        if (now.order !== kept.order) store.keep(now.order)
        now.read.filter { (name, value) -> value !== kept.read[name] }.forEach { (name, value) -> store.keep(name, value) }
        now.conversations.values
            .filter { it.id in listed && it !== kept.conversations[it.id] }
            .forEach(store::keep)
        kept = now
    }

    private companion object {
        const val TITLE = 60
        val ORDER_WRITES = setOf("arrange", "mute", "shelve", "hide", "startMenu")
        val THING_WRITES = setOf("saveItem", "moveItem", "startItem", "removeItem", "putEvent", "finishItem", "undoItem", "changeList")

        val MEMORY_WRITES =
            setOf("removeMemoryNote", "confirmFact", "pinFact", "correctFact", "restoreFact", "answerProposal", "answerImports") +
                "answerFinding"

        val FILE_WRITES = setOf("putFileFolder", "removeFileFolder", "moveFile")

        val ROUTINE_WRITES = setOf("putRoutine", "runRoutine", "removeRoutine")

        val AUTOMATION_WRITES = setOf("putAutomation", "setAutomation", "removeAutomation")

        val FLOW_WRITES = setOf("putFlow", "acceptFlow", "removeFlow")

        /** The writes each kind of answer shows. */
        val SHOWS =
            mapOf(
                "items" to THING_WRITES,
                "itemLists" to THING_WRITES,
                "itemChanges" to THING_WRITES,
                "money" to THING_WRITES,
                "phoneNotices" to THING_WRITES,
                "agenda" to THING_WRITES,
                "boardLine" to setOf("lineUp"),
                "facts" to MEMORY_WRITES,
                "memory" to MEMORY_WRITES,
                "findings" to MEMORY_WRITES,
                "routines" to ROUTINE_WRITES,
                "waits" to setOf("cancelWait"),
                "automations" to AUTOMATION_WRITES,
                "flows" to FLOW_WRITES,
                "fileList" to FILE_WRITES,
                "fileChanges" to setOf("undoCell", "restoreText"),
            )
    }
}
