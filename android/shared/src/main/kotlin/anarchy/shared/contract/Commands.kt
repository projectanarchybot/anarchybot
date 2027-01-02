// What the app asks of the server. The names are those of `Command` in crates/server/src/wire.rs,
// which a test holds this against.
package anarchy.shared.contract

import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.encodeToJsonElement
import kotlinx.serialization.json.put

/** Every command the app may send. */
val COMMANDS_SENT =
    listOf(
        "start",
        "watching",
        "open",
        "older",
        "usual",
        "create",
        "send",
        "steer",
        "stop",
        "resume",
        "answer",
        "answerSaid",
        "shareLocation",
        "answerArrival",
        "confirmPerson",
        "payAlone",
        "alarmDone",
        "listening",
        "arrange",
        "home",
        "addBot",
        "settings",
        "subscribe",
        "unsubscribe",
        "items",
        "saveItem",
        "moveItem",
        "startItem",
        "finishItem",
        "removeItem",
        "boardLine",
        "lineUp",
        "money",
        "agenda",
        "calendars",
        "putEvent",
        "addCalendar",
        "removeCalendar",
        "refreshCalendars",
        "keepRoutines",
        "mute",
        "shelve",
        "hide",
        "search",
        "voice",
        "voiceInstall",
        "voiceCancel",
        "project",
        "checkup",
        "undoAdjustment",
        "pair",
        "setDevice",
    ) + CALL_COMMANDS + PAGE_COMMANDS + REPORT_COMMANDS + NOTICE_COMMANDS + STORE_COMMANDS + CARE_COMMANDS +
        BACKGROUND_COMMANDS + YOU_COMMANDS + MINE_COMMANDS + KEPT_COMMANDS +
        UPKEEP_COMMANDS + CHAT_COMMANDS

/** A command whose refusal the person can do something about, and so is kept until it is answered. */
class Command(
    val type: String,
    val fields: JsonObject,
    val conversationId: String? = null,
    /** Given to something the person wrote that is not a message. */
    private val written: String? = null,
) {
    val isMessage get() = type == "create" || type == "send" || type == "steer"

    /** What the person wrote waits without a connection, even after the app is closed, under this name. */
    val key: String? get() = written ?: ((fields["message"] as? JsonObject)?.get("id") as? JsonPrimitive)?.content

    fun keptAs(key: String) = Command(type, fields, conversationId, key)

    fun frame(request: Long): String =
        JsonObject(fields + ("type" to JsonPrimitive(type)) + ("request" to JsonPrimitive(request))).toString()
}

internal fun written(
    id: String,
    text: String,
    driving: Boolean = false,
    quotes: List<Quote> = emptyList(),
) = buildJsonObject {
    put("id", id)
    put("text", text)
    if (driving) put("driving", true)
    if (quotes.isNotEmpty()) put("quotes", Wire.encodeToJsonElement(ListSerializer(Quote.serializer()), quotes))
}

internal fun texts(values: List<String>) = JsonArray(values.map(::JsonPrimitive))

/** A command about no conversation in particular. */
internal fun plain(
    type: String,
    build: kotlinx.serialization.json.JsonObjectBuilder.() -> Unit = {},
) = Command(type, buildJsonObject(build))

private fun of(
    type: String,
    conversationId: String,
    build: kotlinx.serialization.json.JsonObjectBuilder.() -> Unit = {},
) = Command(
    type,
    buildJsonObject {
        put("conversationId", conversationId)
        build()
    },
    conversationId,
)

object Commands {
    /** How the app looks here. It also tells the server the person has it open: only then may a bot call. */
    fun device(
        theme: String,
        language: String,
    ) = Command(
        "setDevice",
        buildJsonObject {
            put(
                "look",
                buildJsonObject {
                    put("theme", theme)
                    put("language", language)
                    // The app follows the size of the letters of the phone.
                    put("letters", "normal")
                },
            )
        },
    )

    fun open(conversationId: String) = of("open", conversationId)

    /** What the person always asks the bot they only greeted. */
    fun usual(conversationId: String) = of("usual", conversationId)

    fun older(
        conversationId: String,
        before: String,
    ) = of("older", conversationId) { put("before", before) }

    fun create(
        conversationId: String,
        agentIds: List<String>,
        messageId: String,
        text: String,
        folderId: String? = null,
        driving: Boolean = false,
    ) = of("create", conversationId) {
        put("agentIds", texts(agentIds))
        put("message", written(messageId, text, driving))
        folderId?.let { put("folderId", it) }
    }

    /** Another project is the one on screen: what is said of conversations is of it. */
    fun project(projectId: String) = plain("project") { put("projectId", projectId) }

    fun send(
        conversationId: String,
        messageId: String,
        text: String,
        driving: Boolean = false,
        quotes: List<Quote> = emptyList(),
    ) = of("send", conversationId) { put("message", written(messageId, text, driving, quotes)) }

    fun steer(
        conversationId: String,
        agentId: String,
        messageId: String,
        text: String,
        quotes: List<Quote> = emptyList(),
    ) = of("steer", conversationId) {
        put("agentId", agentId)
        put("message", written(messageId, text, quotes = quotes))
    }

    fun stop(
        conversationId: String,
        agentId: String,
    ) = of("stop", conversationId) { put("agentId", agentId) }

    fun resume(
        conversationId: String,
        agentId: String,
    ) = of("resume", conversationId) { put("agentId", agentId) }

    /** `text` goes along with a step of a flow, and `way` says which one it takes. */
    fun answer(
        approvalId: String,
        answer: String,
        text: String? = null,
        way: Int? = null,
    ) = plain("answer") {
        put("approvalId", approvalId)
        put("answer", answer)
        text?.let { put("text", it) }
        way?.let { put("way", it) }
    }

    /** "É você entrando?", answered about who waits at the door. */
    fun answerArrival(
        id: String,
        yes: Boolean,
    ) = plain("answerArrival") {
        put("id", id)
        put("yes", yes)
    }

    /** Answered with the page of the site where the person says it is them, for `action`. */
    fun confirmPerson(action: String) = plain("confirmPerson") { put("action", action) }

    fun payAlone(agentId: String) = plain("payAlone") { put("agentId", agentId) }

    /** Where the device is, for the request that asked; rounded to what it needs. */
    fun shareLocation(
        approvalId: String,
        latitude: Double,
        longitude: Double,
    ) = plain("shareLocation") {
        put("approvalId", approvalId)
        put("latitude", latitude)
        put("longitude", longitude)
    }

    /** A yes or a no said, judged by the server by the rule of the yes of a call. */
    fun answerSaid(
        approvalId: String,
        said: String,
        language: String,
    ) = plain("answerSaid") {
        put("approvalId", approvalId)
        put("said", said)
        put("language", language)
    }

    fun listening(language: String) = plain("listening") { put("language", language) }

    /** Takes off the mark the person put on a conversation to see it later: it was read. */
    fun markRead(conversationId: String) = arrange("unread", conversationId, pinned = false)

    fun home() = plain("home")

    fun addBot(
        agentId: String,
        name: String,
        does: String,
        shape: String,
        color: String,
    ) = plain("addBot") {
        put("agentId", agentId)
        put("name", name)
        put("role", does)
        put("instructions", does)
        put("shape", shape)
        put("color", color)
    }

    fun settings() = plain("settings")

    fun subscribe(
        endpoint: String,
        p256dh: String,
        auth: String,
        language: String,
    ) = plain("subscribe") {
        put("endpoint", endpoint)
        put("p256dh", p256dh)
        put("auth", auth)
        put("language", language)
        put("app", true)
    }

    fun unsubscribe() = plain("unsubscribe")

    /** What was done about an ask of the alarms; `problem` says why nothing was. */
    fun alarmDone(
        id: String,
        problem: String?,
        alarms: List<Alarm> = emptyList(),
    ) = plain("alarmDone") {
        put("id", id)
        problem?.let { put("problem", it) }
        put("alarms", Wire.encodeToJsonElement(ListSerializer(Alarm.serializer()), alarms))
    }

    /** The things that pass, a page at a time. Without `kind`, of all of them. */
    fun items(
        page: Int,
        stage: String? = null,
        from: String? = null,
        to: String? = null,
        done: Boolean? = null,
        doneSince: Long? = null,
        kind: String? = null,
        list: String? = null,
        text: String? = null,
    ) = plain("items") {
        kind?.let { put("kind", it) }
        list?.let { put("list", it) }
        text?.let { put("text", it) }
        stage?.let { put("stage", it) }
        from?.let { put("from", it) }
        to?.let { put("to", it) }
        done?.let { put("done", it) }
        doneSince?.let { put("doneSince", it) }
        put("page", page)
    }

    /** `item` has what changes of it, and the version it was read at, 0 for a new one. */
    fun saveItem(item: JsonObject) = plain("saveItem") { put("item", item) }

    fun moveItem(
        id: String,
        stage: String,
        before: String? = null,
    ) = plain("moveItem") {
        put("id", id)
        put("stage", stage)
        before?.let { put("before", it) }
    }

    /** `at` says which dose of a medicine, `HH:MM`. */
    fun finishItem(
        id: String,
        done: Boolean,
        at: String? = null,
    ) = plain("finishItem") {
        put("id", id)
        put("done", done)
        at?.let { put("at", it) }
    }

    fun startItem(id: String) = plain("startItem") { put("id", id) }

    fun removeItem(id: String) = plain("removeItem") { put("id", id) }

    fun boardLine() = plain("boardLine")

    fun lineUp(
        projectId: String,
        ids: List<String>,
    ) = plain("lineUp") {
        put("projectId", projectId)
        put("ids", texts(ids))
    }

    /** What a month spent, in `YYYY-MM`. */
    fun money(month: String) = plain("money") { put("month", month) }

    fun agenda(
        from: String,
        to: String,
    ) = plain("agenda") {
        put("from", from)
        put("to", to)
    }

    fun calendars() = plain("calendars")

    fun putEvent(event: JsonObject) = plain("putEvent") { put("event", event) }

    /** Takes an event out of its calendar. */
    fun takeOut(eventId: String) =
        putEvent(
            buildJsonObject {
                put("id", eventId)
                put("remove", true)
            },
        )

    fun addCalendar(calendar: JsonObject) = plain("addCalendar") { put("calendar", calendar) }

    fun removeCalendar(id: String) = plain("removeCalendar") { put("id", id) }

    fun refreshCalendars() = plain("refreshCalendars")

    fun keepRoutines(keep: Boolean) = plain("keepRoutines") { put("keep", keep) }

    /** Takes a bot or a group ahead of `before`, or marks a conversation as not read when `pinned`. */
    fun arrange(
        kind: String,
        id: String,
        pinned: Boolean,
        before: String? = null,
    ) = plain("arrange") {
        put("kind", kind)
        put("id", id)
        put("pinned", pinned)
        before?.let { put("before", it) }
    }

    /** Without `lasting` the notices are back on. */
    fun mute(
        kind: String,
        id: String,
        lasting: String? = null,
    ) = plain("mute") {
        put("kind", kind)
        put("id", id)
        lasting?.let { put("lasting", it) }
    }

    fun shelve(
        agentId: String,
        folderId: String?,
    ) = plain("shelve") {
        put("agentId", agentId)
        folderId?.let { put("folderId", it) }
    }

    fun hide(
        agentIds: List<String>,
        hidden: Boolean,
    ) = plain("hide") {
        put("agentIds", texts(agentIds))
        put("hidden", hidden)
    }

    /** In one project, or in all of them without it. */
    fun search(
        text: String,
        projectId: String? = null,
    ) = plain("search") {
        put("text", text)
        projectId?.let { put("projectId", it) }
    }

    fun voice() = plain("voice")

    fun voiceInstall(english: Boolean) = plain("voiceInstall") { put("english", english) }

    fun voiceCancel() = plain("voiceCancel")

    fun routines() = plain("routines")

    fun runRoutine(id: String) = plain("runRoutine") { put("id", id) }

    fun automations() = plain("automations")

    fun setAutomation(
        id: String,
        on: Boolean,
    ) = plain("setAutomation") {
        put("id", id)
        put("on", on)
    }

    fun unreadMail() = plain("mailList") { put("unread", true) }

    fun mailDrafts() = plain("mailDrafts")

    /** `changedAt` is that of the draft as seen: one changed since is not sent. */
    fun sendMailDraft(
        id: String,
        changedAt: Long,
        chaseDays: Int? = null,
    ) = plain("sendMailDraft") {
        put("id", id)
        put("changedAt", changedAt)
        chaseDays?.let { put("chaseDays", it) }
    }

    fun accountLimits() = plain("accountLimits")

    /** Until when they start nothing; without it, they stay paused. */
    fun pause(
        agentIds: List<String>,
        until: Long? = null,
    ) = plain("pause") {
        put("agentIds", texts(agentIds))
        until?.let { put("until", it) }
    }

    fun checkup() = plain("checkup")

    fun undoAdjustment(id: String) = plain("undoAdjustment") { put("id", id) }

    fun pair() = plain("pair")
}
