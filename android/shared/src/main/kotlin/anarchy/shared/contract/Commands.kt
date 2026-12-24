// What the app asks of the server. The names are those of `Command` in crates/server/src/wire.rs,
// which a test holds this against.
package anarchy.shared.contract

import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/** Every command the app may send. */
val COMMANDS_SENT =
    listOf(
        "start",
        "watching",
        "open",
        "older",
        "create",
        "send",
        "steer",
        "stop",
        "resume",
        "answer",
        "home",
        "addBot",
        "settings",
        "subscribe",
        "unsubscribe",
        "items",
        "saveItem",
        "moveItem",
        "startItem",
        "removeItem",
        "boardLine",
        "lineUp",
        "agenda",
        "calendars",
        "putEvent",
        "addCalendar",
        "removeCalendar",
        "refreshCalendars",
        "keepRoutines",
        "arrange",
        "mute",
        "shelve",
        "hide",
        "search",
        "voice",
        "voiceInstall",
        "voiceCancel",
        "project",
    )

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

private fun written(
    id: String,
    text: String,
) = buildJsonObject {
    put("id", id)
    put("text", text)
}

private fun texts(values: List<String>) = JsonArray(values.map(::JsonPrimitive))

/** A command about no conversation in particular. */
private fun plain(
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
    fun open(conversationId: String) = of("open", conversationId)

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
    ) = of("create", conversationId) {
        put("agentIds", texts(agentIds))
        put("message", written(messageId, text))
        folderId?.let { put("folderId", it) }
    }

    /** Another project is the one on screen: what is said of conversations is of it. */
    fun project(projectId: String) = plain("project") { put("projectId", projectId) }

    fun send(
        conversationId: String,
        messageId: String,
        text: String,
    ) = of("send", conversationId) { put("message", written(messageId, text)) }

    fun steer(
        conversationId: String,
        agentId: String,
        messageId: String,
        text: String,
    ) = of("steer", conversationId) {
        put("agentId", agentId)
        put("message", written(messageId, text))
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

    /** The things that pass, a page at a time. */
    fun items(
        page: Int,
        stage: String? = null,
        from: String? = null,
        to: String? = null,
        done: Boolean? = null,
        doneSince: Long? = null,
    ) = plain("items") {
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
}
