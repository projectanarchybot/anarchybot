// What the server says, as far as the apps use it. The source is web/src/lib/protocol.ts and
// crates/server/src/wire.rs: what is not used is not declared, and what is not declared is ignored.
package anarchy.shared.contract

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

val Wire =
    Json {
        ignoreUnknownKeys = true
        explicitNulls = false
        coerceInputValues = true
    }

@Serializable
data class Me(
    val id: String,
    val role: String = "owner",
)

@Serializable
data class Person(
    val id: String,
    val name: String = "",
)

@Serializable
data class Mode(
    val personId: String,
    val assistantId: String? = null,
    val callsMe: String? = null,
)

@Serializable
data class Agent(
    val id: String,
    val name: String,
    val role: String = "",
    val shape: String = "petals",
    val color: String = "blue",
    val removed: Boolean = false,
    val freeSince: Long? = null,
)

@Serializable
data class ConversationSummary(
    val id: String,
    val title: String = "",
    val agentIds: List<String> = emptyList(),
    val latest: String = "",
    val waiting: Int = 0,
    val updatedAt: Long = 0,
)

@Serializable
data class Doing(
    val kind: String,
    val target: String = "",
)

@Serializable
data class Proposed(
    val setting: String,
    val name: String? = null,
    val before: String = "",
    val after: String = "",
)

@Serializable
data class Approval(
    val id: String,
    val kind: String,
    val target: String = "",
    val command: String? = null,
    val reason: String? = null,
    val expiresAt: Long = 0,
    val answer: String? = null,
    val change: Proposed? = null,
)

/** The requests a yes or a no answers from where one is, having read a line of them. */
val AT_A_GLANCE = setOf("read", "search", "edit", "command", "web", "tool", "ask", "press", "fill")

@Serializable
data class Request(
    val conversationId: String,
    val projectId: String = "",
    val title: String = "",
    val messageId: String,
    val agentId: String,
    val at: Long = 0,
    val approval: Approval,
)

@Serializable
data class Activity(
    val agentId: String,
    val state: String,
    val since: Long? = null,
    val step: Doing? = null,
    val writing: Boolean = false,
    val position: Int? = null,
    val kind: String? = null,
    val message: String? = null,
    val approval: Doing? = null,
)

@Serializable
data class Live(
    val conversationId: String,
    val activity: Activity,
)

@Serializable
data class Project(
    val id: String,
    val name: String = "",
)

@Serializable
data class Workspace(
    val me: Me? = null,
    val people: List<Person> = emptyList(),
    val project: Project? = null,
    val agents: List<Agent> = emptyList(),
    val modes: List<Mode> = emptyList(),
    val conversations: List<ConversationSummary> = emptyList(),
    val requests: List<Request> = emptyList(),
    val live: List<Live> = emptyList(),
    val runs: List<FlowRun> = emptyList(),
    /** `off` or `on`, and nothing where the server cannot hear and speak. */
    val voice: String? = null,
)

@Serializable
data class RunStep(
    val state: String = "next",
)

/** A flow on its way, step by step. */
@Serializable
data class FlowRun(
    val id: String,
    val conversationId: String,
    val name: String = "",
    val state: String = "running",
    val step: Int = 0,
    val waiting: Boolean = false,
    val steps: List<RunStep> = emptyList(),
)

@Serializable
data class Step(
    val id: String,
    val kind: String,
    val target: String = "",
    val status: String = "running",
    val tookMs: Long? = null,
)

@Serializable
data class Asked(
    val agentId: String,
    val task: String = "",
    val insteadOf: String? = null,
)

@Serializable
data class Adjustment(
    val id: String,
    val before: String? = null,
    val undone: Boolean = false,
)

@Serializable
data class Message(
    val id: String,
    val agentId: String? = null,
    val at: Long = 0,
    val text: String = "",
    val steps: List<Step> = emptyList(),
    val approval: Approval? = null,
    val open: Boolean = false,
    val readBy: String? = null,
    val routine: String? = null,
    val app: String? = null,
    val asked: Asked? = null,
    /** What the bot changed of how things are, which the person can take back. */
    val adjustments: List<Adjustment> = emptyList(),
)

@Serializable
data class Attachment(
    val id: String,
    val name: String,
    val bytes: Long = 0,
    val kind: String = "other",
)

@Serializable
data class Conversation(
    val id: String,
    val title: String = "",
    val agentIds: List<String> = emptyList(),
    val messages: List<Message> = emptyList(),
    val hasOlder: Boolean = false,
    val activities: List<Activity> = emptyList(),
    val attachments: List<Attachment> = emptyList(),
    val meetings: List<Meeting> = emptyList(),
)

@Serializable
data class Older(
    val messages: List<Message> = emptyList(),
    val hasOlder: Boolean = false,
)

@Serializable
data class Ready(
    val conversationId: String,
    val title: String = "",
    val agentId: String,
    val at: Long = 0,
)

@Serializable
data class Coming(
    val agentId: String,
    val name: String = "",
    val at: Long = 0,
)

@Serializable
data class Home(
    val callsMe: String = "",
    val ready: List<Ready> = emptyList(),
    val coming: List<Coming> = emptyList(),
)

/** One thing to hear, spoken by the server at `/listen/{id}`. */
@Serializable
data class Piece(
    val id: String,
    val title: String = "",
    val agentId: String? = null,
)

@Serializable
data class HeardGroup(
    val kind: String,
    val at: Long = 0,
    val pieces: List<Piece> = emptyList(),
)

@Serializable
data class Listening(
    /** Whether the server can speak them. */
    val voice: Boolean = false,
    val groups: List<HeardGroup> = emptyList(),
)

/** What the server tells of the call of this app. Its sound comes apart, in binary frames. */
@Serializable
data class CallNews(
    val callId: String,
    val news: String,
    val state: String? = null,
    val number: Int = 0,
    val text: String = "",
)
