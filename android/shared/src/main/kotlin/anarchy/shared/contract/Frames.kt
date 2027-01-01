// A frame from the server, told apart by its `type`.
package anarchy.shared.contract

import kotlinx.serialization.KSerializer
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull

sealed interface Frame {
    class Welcome(
        val run: String,
        val me: Me?,
        /** What the server says it speaks and the oldest it takes. One that says nothing is the first. */
        val contract: Int = 1,
        val least: Int = 1,
        val version: String? = null,
        /** What the person calls the computer of the server. */
        val name: String? = null,
    ) : Frame

    class Reply(
        val request: Long,
        val error: String?,
        val reason: String,
        val body: JsonObject,
    ) : Frame

    class Call(
        val news: CallNews,
    ) : Frame

    class Phoned(
        val phone: Phone,
    ) : Frame

    /** The background of the person, kept as it came. */
    class Backdrop(
        val background: JsonElement,
    ) : Frame

    /** The phone is asked about its alarms. */
    class Ring(
        val ask: AlarmAsk,
    ) : Frame

    class Look(
        val setting: String,
        val value: String,
    ) : Frame

    class Teams(
        val workspace: Workspace,
    ) : Frame

    /** The order of whoever this is: sent as the connection opens, and again when it changes. */
    class Order(
        val order: Arrangement,
    ) : Frame

    /** What changes inside one conversation. `seq` is where the next connection goes on from. */
    class Change(
        val seq: Long?,
        val conversationId: String,
        val event: Event,
    ) : Frame
}

sealed interface Event {
    class Whole(
        val conversation: Conversation,
    ) : Event

    class Team(
        val agentIds: List<String>,
    ) : Event

    class Title(
        val title: String,
    ) : Event

    data object Removed : Event

    class Gone(
        val messageId: String,
    ) : Event

    class Said(
        val message: Message,
    ) : Event

    class Text(
        val messageId: String,
        val text: String,
    ) : Event

    class Stepped(
        val messageId: String,
        val step: Step,
    ) : Event

    class Asks(
        val messageId: String,
        val approval: Approval,
    ) : Event

    class Closed(
        val messageId: String,
    ) : Event

    class Marked(
        val messageId: String,
        val readBy: String?,
    ) : Event

    class Carded(
        val messageId: String,
        val card: AnswerCard,
    ) : Event

    class Activities(
        val activities: List<Activity>,
    ) : Event

    class Attachments(
        val attachments: List<Attachment>,
    ) : Event

    class Calls(
        val calls: List<CallRecord>,
    ) : Event

    class Meetings(
        val meetings: List<Meeting>,
    ) : Event

    /** The services offered under the answers of a conversation, to one person. */
    class Offered(
        val personId: String,
        val offers: List<ServiceOffer>,
    ) : Event

    /** Something this app does not show. It still counts where the next connection goes on. */
    data object Other : Event
}

/** The names of the server events the app reads, which a test holds against `wire.rs`. */
val EVENTS_READ =
    listOf(
        "welcome",
        "reply",
        "appearance",
        "alarm",
        "workspace",
        "call",
        "arranged",
        "background",
        "conversation",
        "team",
        "title",
        "removed",
        "gone",
        "message",
        "text",
        "step",
        "approval",
        "closed",
        "marked",
        "carded",
        "activities",
        "attachments",
        "meetings",
        "phone",
        "calls",
    )

/** The news of a call the app reads, held against `talking.rs`. */
val CALL_NEWS_READ = listOf("state", "heard", "sentence", "shown", "hush", "endingSoon", "moved", "ended")

private fun <T> JsonObject.read(
    name: String,
    serializer: KSerializer<T>,
): T = Wire.decodeFromJsonElement(serializer, getValue(name))

private fun JsonObject.words(name: String): String? = get(name)?.jsonPrimitive?.takeIf { it.isString }?.content

/** A number of the contract: one that says nothing speaks the first. */
private fun JsonObject.number(name: String): Int = get(name)?.jsonPrimitive?.longOrNull?.toInt() ?: 1

private fun JsonObject.need(name: String): String = requireNotNull(words(name)) { "a frame without $name" }

/** Nothing comes of a frame this app has no use for. */
fun frameOf(text: String): Frame? {
    val json = Wire.parseToJsonElement(text).jsonObject
    return when (val type = json.words("type")) {
        "welcome" ->
            Frame.Welcome(
                json.need("run"),
                json["me"]?.let { Wire.decodeFromJsonElement(Me.serializer(), it) },
                json.number("contract"),
                json.number("least"),
                json.words("version"),
                json.words("name"),
            )
        "reply" ->
            Frame.Reply(
                requireNotNull(json["request"]?.jsonPrimitive?.longOrNull),
                json.words("error"),
                json.words("reason") ?: "server",
                json,
            )
        "appearance" -> Frame.Look(json.need("setting"), json.need("value"))
        "alarm" -> Frame.Ring(Wire.decodeFromJsonElement(AlarmAsk.serializer(), json))
        "workspace" -> Frame.Teams(json.read("workspace", Workspace.serializer()))
        "call" -> Frame.Call(Wire.decodeFromJsonElement(CallNews.serializer(), json))
        "phone" -> Frame.Phoned(json.read("phone", Phone.serializer()))
        "background" -> Frame.Backdrop(json.getValue("background"))
        "arranged" -> Frame.Order(json.read("order", Arrangement.serializer()))
        null -> null
        else -> changeOf(type, json)
    }
}

private fun changeOf(
    type: String,
    json: JsonObject,
): Frame? {
    val seq = json["seq"]?.jsonPrimitive?.longOrNull
    if (type == "conversation") {
        val conversation = json.read("conversation", Conversation.serializer())
        return Frame.Change(seq, conversation.id, Event.Whole(conversation))
    }
    val conversationId = json.words("conversationId") ?: return null

    fun messageId() = json.need("messageId")
    val event =
        when (type) {
            "team" -> Event.Team(json.getValue("agentIds").jsonArray.map { it.jsonPrimitive.content })
            "title" -> Event.Title(json.need("title"))
            "removed" -> Event.Removed
            "gone" -> Event.Gone(messageId())
            "message" -> Event.Said(json.read("message", Message.serializer()))
            "text" -> Event.Text(messageId(), json.need("text"))
            "step" -> Event.Stepped(messageId(), json.read("step", Step.serializer()))
            "approval" -> Event.Asks(messageId(), json.read("approval", Approval.serializer()))
            "closed" -> Event.Closed(messageId())
            "marked" -> Event.Marked(messageId(), json.words("readBy"))
            "carded" -> Event.Carded(messageId(), json.read("card", AnswerCard.serializer()))
            "activities" -> Event.Activities(json.read("activities", ListSerializer(Activity.serializer())))
            "attachments" -> Event.Attachments(json.read("attachments", ListSerializer(Attachment.serializer())))
            "calls" -> Event.Calls(json.read("calls", ListSerializer(CallRecord.serializer())))
            "meetings" -> Event.Meetings(json.read("meetings", ListSerializer(Meeting.serializer())))
            "serviceOffers" ->
                Event.Offered(json.need("personId"), json.read("offers", ListSerializer(ServiceOffer.serializer())))
            else -> Event.Other
        }
    return Frame.Change(seq, conversationId, event)
}
