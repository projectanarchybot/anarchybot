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
        "answerSaid",
        "listening",
        "arrange",
        "callStart",
        "callBack",
        "callHangUp",
        "callPlayed",
        "home",
        "addBot",
        "settings",
        "subscribe",
        "unsubscribe",
        "items",
        "saveItem",
        "startItem",
        "finishItem",
        "agenda",
        "routines",
        "runRoutine",
        "automations",
        "setAutomation",
        "mailList",
        "mailDrafts",
        "sendMailDraft",
        "accountLimits",
        "pause",
        "checkup",
        "undoAdjustment",
        "pair",
    )

/** A command whose refusal the person can do something about, and so is kept until it is answered. */
class Command(
    val type: String,
    val fields: JsonObject,
    val conversationId: String? = null,
) {
    /** A message of the person: it waits without a connection, even after the app is closed. */
    val isMessage get() = type == "create" || type == "send" || type == "steer"

    fun frame(request: Long): String =
        JsonObject(fields + ("type" to JsonPrimitive(type)) + ("request" to JsonPrimitive(request))).toString()
}

private fun written(
    id: String,
    text: String,
    driving: Boolean = false,
) = buildJsonObject {
    put("id", id)
    put("text", text)
    if (driving) put("driving", true)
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
        driving: Boolean = false,
    ) = of("create", conversationId) {
        put("agentIds", texts(agentIds))
        put("message", written(messageId, text, driving))
    }

    fun send(
        conversationId: String,
        messageId: String,
        text: String,
        driving: Boolean = false,
    ) = of("send", conversationId) { put("message", written(messageId, text, driving)) }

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

    fun answer(
        approvalId: String,
        answer: String,
    ) = Command(
        "answer",
        buildJsonObject {
            put("approvalId", approvalId)
            put("answer", answer)
        },
    )

    /** A yes or a no said, judged by the server by the rule of the yes of a call. */
    fun answerSaid(
        approvalId: String,
        said: String,
        language: String,
    ) = Command(
        "answerSaid",
        buildJsonObject {
            put("approvalId", approvalId)
            put("said", said)
            put("language", language)
        },
    )

    fun listening(language: String) = Command("listening", buildJsonObject { put("language", language) })

    /** Takes off the mark the person put on a conversation to see it later: it was read. */
    fun markRead(conversationId: String) =
        Command(
            "arrange",
            buildJsonObject {
                put("kind", "unread")
                put("id", conversationId)
                put("pinned", false)
            },
        )

    fun callStart(
        conversationId: String,
        language: String,
    ) = Command(
        "callStart",
        buildJsonObject {
            put("conversationId", conversationId)
            put("language", language)
        },
    )

    /** The line of this app's call came back. */
    fun callBack(callId: String) = Command("callBack", buildJsonObject { put("callId", callId) })

    fun callHangUp(callId: String) = Command("callHangUp", buildJsonObject { put("callId", callId) })

    /** The latest sentence that began to sound, and whether all the sound has played. */
    fun callPlayed(
        callId: String,
        sentence: Int,
        done: Boolean,
    ) = Command(
        "callPlayed",
        buildJsonObject {
            put("callId", callId)
            put("sentence", sentence)
            put("done", done)
        },
    )

    fun home() = Command("home", JsonObject(emptyMap()))

    fun addBot(
        agentId: String,
        name: String,
        does: String,
        shape: String,
        color: String,
    ) = Command(
        "addBot",
        buildJsonObject {
            put("agentId", agentId)
            put("name", name)
            put("role", does)
            put("instructions", does)
            put("shape", shape)
            put("color", color)
        },
    )

    fun settings() = Command("settings", JsonObject(emptyMap()))

    fun subscribe(
        endpoint: String,
        p256dh: String,
        auth: String,
        language: String,
    ) = Command(
        "subscribe",
        buildJsonObject {
            put("endpoint", endpoint)
            put("p256dh", p256dh)
            put("auth", auth)
            put("language", language)
            put("app", true)
        },
    )

    fun unsubscribe() = Command("unsubscribe", JsonObject(emptyMap()))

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

    fun startItem(id: String) = plain("startItem") { put("id", id) }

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

    fun agenda(
        from: String,
        to: String,
    ) = plain("agenda") {
        put("from", from)
        put("to", to)
    }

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

    /** `changedAt` is of the draft the person saw. */
    fun sendMailDraft(
        id: String,
        changedAt: Long,
    ) = plain("sendMailDraft") {
        put("id", id)
        put("changedAt", changedAt)
    }

    fun accountLimits() = plain("accountLimits")

    /** Without `until` they stay paused. */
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
