// The calls with a bot and the meetings of a group: what the server tells of them and what is asked
// about them, as web/src/lib/protocol.ts declares it.
package anarchy.shared.contract

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

@Serializable
data class Ringing(
    val id: String,
    val agentId: String,
    val conversationId: String,
)

/** The call a person is on, in whatever device. */
@Serializable
data class Ongoing(
    val id: String,
    val agentId: String,
    val conversationId: String,
    val since: Long = 0,
    /** The device it is on is a phone. */
    val phone: Boolean = false,
)

/** The calls of whoever the app is: one that rings for them, and the one they are on anywhere. */
@Serializable
data class Phone(
    val ringing: Ringing? = null,
    val ongoing: Ongoing? = null,
)

/** A call that ended, as its conversation shows it. */
@Serializable
data class CallRecord(
    val id: String,
    val agentId: String,
    val startedAt: Long = 0,
    val endedAt: Long = 0,
    /** Absent when too little was said for one. */
    val summary: String? = null,
    /** The titles of what was made during it. */
    val arranged: List<String> = emptyList(),
)

@Serializable
data class MeetingBot(
    val agentId: String,
    /** It did not answer in its turn, or was not ready in time. */
    val missed: Boolean = false,
    /** The first task of theirs that is open. */
    val task: String? = null,
)

@Serializable
data class Topic(
    val id: Long,
    val title: String,
    val agentId: String? = null,
    val minutes: Int = 0,
    /** `done`, `now` or `next`. */
    val state: String = "next",
    /** Of what was agreed the time before. */
    val recap: Boolean = false,
)

@Serializable
data class Point(
    val id: String,
    /** `decided`, `task` or `open`, which only the person can settle. */
    val kind: String,
    val text: String = "",
    val agentId: String? = null,
    /** `YYYY-MM-DD`. */
    val due: String? = null,
    val topic: String = "",
    val options: List<String> = emptyList(),
    /** The switch of a task. */
    val kept: Boolean = false,
    val confirmed: Boolean = false,
)

@Serializable
data class Figure(
    val label: String = "",
    val value: String = "",
    val note: String? = null,
    val tone: String? = null,
    /** Of a line of a list to tick, which has no label. */
    val text: String = "",
    val done: Boolean = false,
)

/** One thing a bot puts on the screen of a meeting. What each kind has not is left empty. */
@Serializable
data class Shown(
    val kind: String,
    val title: String? = null,
    val text: String = "",
    val columns: List<String> = emptyList(),
    val rows: List<List<String>> = emptyList(),
    /** Of a chart: a name and a number each. */
    val points: List<JsonArray> = emptyList(),
    val unit: String? = null,
    val items: List<Figure> = emptyList(),
    /** Of a picture. */
    val alt: String? = null,
)

@Serializable
data class Meeting(
    val id: String,
    val conversationId: String,
    val title: String = "",
    /** The bot that conducts it and writes what was said. */
    val chair: String,
    /** `planned`, `going` or `ended`. */
    val state: String,
    val byVoice: Boolean = false,
    val toBoard: Boolean = false,
    /** `once`, `week` or `day`. */
    val every: String = "once",
    /** Monday is 1. */
    val weekday: Int = 1,
    /** `HH:MM`, empty when no hour was set. */
    val at: String = "",
    val turnLimit: Int? = null,
    val turns: Int = 0,
    /** A question to the person waits for their answer. */
    val asking: Boolean = false,
    val bots: List<MeetingBot> = emptyList(),
    val topics: List<Topic> = emptyList(),
    val points: List<Point> = emptyList(),
    /** Who asked to speak. */
    val hands: List<String> = emptyList(),
    val speaker: String? = null,
    val shown: List<Shown> = emptyList(),
    val summary: String? = null,
    val firstMessage: String? = null,
    val startedAt: Long? = null,
    val endedAt: Long? = null,
    /** When the clock begins it. */
    val nextAt: Long? = null,
    /** Another one ended in this conversation before. */
    val previous: Boolean = false,
    /** About how many requests it takes. */
    val requests: Int = 0,
)

/** A topic as it is written: the server refuses any other key. */
@Serializable
data class TopicEdit(
    /** Absent for a new one. */
    val id: Long? = null,
    val title: String,
    val agentId: String? = null,
    val minutes: Int,
)

/** What the person decides about a meeting. All but the limit must be said. */
@Serializable
data class MeetingEdit(
    val bots: List<String>,
    val topics: List<TopicEdit>,
    val toBoard: Boolean,
    val every: String,
    val weekday: Int,
    val at: String,
    val turnLimit: Int? = null,
)

/** Every command of a call or a meeting the app may send. */
val CALL_COMMANDS =
    listOf(
        "callStart",
        "callAnswer",
        "callDecline",
        "callTake",
        "callBack",
        "callHangUp",
        "callPlayed",
        "callCardShown",
        "meetingPlan",
        "meetingSave",
        "meetingStart",
        "meetingPass",
        "meetingEnd",
        "meetingKeep",
        "meetingConfirm",
    )

object CallCommands {
    private fun of(
        type: String,
        key: String,
        value: String,
        more: JsonObjectBuilder.() -> Unit = {},
    ) = Command(
        type,
        buildJsonObject {
            put(key, value)
            more()
        },
    )

    /** What says how to take a call here: in which language, and that this is a phone. */
    private fun JsonObjectBuilder.here(language: String) {
        put("language", language)
        put("phone", true)
    }

    fun start(
        conversationId: String,
        language: String,
    ) = of("callStart", "conversationId", conversationId) { here(language) }

    fun answer(
        ringId: String,
        language: String,
    ) = of("callAnswer", "ringId", ringId) { here(language) }

    fun decline(ringId: String) = of("callDecline", "ringId", ringId)

    /** Brings here the call that is on another device. */
    fun take(
        callId: String,
        language: String,
    ) = of("callTake", "callId", callId) { here(language) }

    /** The line of this app's call came back. */
    fun back(callId: String) = of("callBack", "callId", callId)

    fun hangUp(callId: String) = of("callHangUp", "callId", callId)

    /** The latest sentence that began to sound, and whether all the sound has played. */
    fun played(
        callId: String,
        sentence: Int,
        done: Boolean,
    ) = of("callPlayed", "callId", callId) {
        put("sentence", sentence)
        put("done", done)
    }

    fun cardShown(
        callId: String,
        approvalId: String,
    ) = of("callCardShown", "callId", callId) { put("approvalId", approvalId) }
}

object MeetingCommands {
    private fun of(
        type: String,
        id: String,
    ) = Command(type, buildJsonObject { put("id", id) })

    fun plan(
        conversationId: String,
        zone: String,
    ) = Command(
        "meetingPlan",
        buildJsonObject {
            put("conversationId", conversationId)
            put("zone", zone)
        },
    )

    fun save(
        id: String,
        edit: MeetingEdit,
    ) = Command(
        "meetingSave",
        buildJsonObject {
            put("id", id)
            put("edit", Wire.encodeToJsonElement(MeetingEdit.serializer(), edit))
        },
    )

    /** Begins it in writing: by voice, the call begins it. */
    fun start(id: String) = of("meetingStart", id)

    /** The turn of a meeting goes on to the next. */
    fun pass(id: String) = of("meetingPass", id)

    fun end(id: String) = of("meetingEnd", id)

    fun keep(
        id: String,
        point: String,
        kept: Boolean,
    ) = Command(
        "meetingKeep",
        buildJsonObject {
            put("id", id)
            put("point", point)
            put("kept", kept)
        },
    )

    fun confirm(id: String) = of("meetingConfirm", id)
}
