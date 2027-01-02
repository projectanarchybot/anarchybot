// What the server says, as far as the apps use it. The source is web/src/lib/protocol.ts and
// crates/server/src/wire.rs: what is not used is not declared, and what is not declared is ignored.
package anarchy.shared.contract

import kotlinx.serialization.SerialName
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
    val role: String = "member",
    /** The role with a name they were given. */
    val roleId: String? = null,
    /** Absent while the person is here. */
    val seenAt: Long? = null,
    /** The title of the conversation the person has on screen. */
    val at: String? = null,
)

@Serializable
data class Mode(
    val personId: String,
    val assistantId: String? = null,
    val callsMe: String? = null,
    /** Who turned the advanced mode on is offered more choices. */
    val advanced: Boolean = false,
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
    /** What runs it (`claude`, `codex` or `acp`) and on which model, which say whether it sees what is shown to it. */
    val engine: String = "",
    val model: String = "",
    /** Until when it starts nothing. */
    val pausedUntil: Long? = null,
    /** Kept with its conversations, and out of work until brought back. */
    val retired: Boolean = false,
    /** What it spent this month. */
    val spentUsd: Double = 0.0,
    /** Part of `spentUsd` was worked out from tokens. */
    val spentEstimated: Boolean = false,
    /** Lent only to be used: its page is not changed. */
    val useOnly: Boolean = false,
)

/** The models of a service of models, or of another tool. */
@Serializable
data class ProviderModels(
    val id: String,
    val name: String = "",
    val models: List<String> = emptyList(),
)

/** Every model a bot may be given: by program, by service of models and by other tool. */
@Serializable
data class Models(
    val claude: List<String> = emptyList(),
    val codex: List<String> = emptyList(),
    val providers: List<ProviderModels> = emptyList(),
    val tools: List<ProviderModels> = emptyList(),
)

@Serializable
data class ConversationSummary(
    val id: String,
    val title: String = "",
    val agentIds: List<String> = emptyList(),
    val latest: String = "",
    val waiting: Int = 0,
    val updatedAt: Long = 0,
    /** Nothing for a loose one. */
    val folderId: String? = null,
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
    /** Asked every time, so "always" is not offered. */
    val eachTime: Boolean = false,
    /** A call for a proof of being human, which is done in the browser. */
    val proof: Boolean = false,
)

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
    val path: String = "",
)

/** What was spent this month, and the limit of everybody. */
@Serializable
data class Spend(
    val usedUsd: Double = 0.0,
    val limitUsd: Double? = null,
    val estimated: Boolean = false,
)

@Serializable
data class Workspace(
    val me: Me? = null,
    val people: List<Person> = emptyList(),
    val spend: Spend? = null,
    val project: Project? = null,
    val projects: List<Project> = emptyList(),
    /** A browser for the bots is on the server. */
    val browser: Boolean = false,
    val agents: List<Agent> = emptyList(),
    val modes: List<Mode> = emptyList(),
    val conversations: List<ConversationSummary> = emptyList(),
    val requests: List<Request> = emptyList(),
    val live: List<Live> = emptyList(),
    val groups: List<Group> = emptyList(),
    val folders: List<Folder> = emptyList(),
    val runs: List<FlowRun> = emptyList(),
    /** Who has a calendar linked. */
    val calendarOf: List<String> = emptyList(),
    /** Who has an account of e-mail linked, and what says its messages changed. */
    val mailOf: List<String> = emptyList(),
    val mailRev: Long = 0,
    /** Another one means the things, or the events, are to be asked for again. */
    val itemsRev: Long = 0,
    val calendarRev: Long = 0,
    /** Another one means what is known of the person is to be asked for again. */
    val memoryRev: Long = 0,
    /** Another one means the files are to be asked for again. */
    val filesRev: Long = 0,
    val automationsRev: Long = 0,
    /** Another one means what the bots made is to be asked for again. */
    val pagesRev: Long = 0,
    val flowsRev: Long = 0,
    /** Goes up when what is linked changes. */
    val connectorsRev: Long = 0,
    val skillsRev: Long = 0,
    /** `off` or `on`, and nothing where the server cannot hear and speak. */
    val voice: String? = null,
    val models: Models = Models(),
    /** What a call needs is on the server. */
    val calls: Boolean = false,
    /** What the person called the computer of the server, once they named it. */
    val serverName: String? = null,
    /** Whether somebody chose that name, and it is not only the computer's. */
    val serverNamed: Boolean = false,
    /** The account of the service, for the owner of a program that has one. */
    val anywhere: Anywhere? = null,
    val botsPaused: Boolean = false,
    /** For the owners, while the server is being removed. */
    val removal: Removing? = null,
    /** Set while the program is about to start again. */
    val restarting: Restarting? = null,
    /** For an hour after the server was out. */
    val wasOut: WasOut? = null,
)

/** `at` is when the erasing starts, absent while the copy is made. */
@Serializable
data class Removing(
    val at: Long? = null,
    val download: Boolean = false,
    val erasing: Boolean = false,
    val programGoes: Boolean = false,
)

@Serializable
data class Restarting(
    val at: Long,
    val update: Boolean = false,
)

@Serializable
data class WasOut(
    val from: Long,
    val at: Long,
    val why: String? = null,
)

/** Who came with a ticket of the account and waits to be let in, oldest first. */
@Serializable
data class Anywhere(
    val arrivals: List<Arrival> = emptyList(),
    /** Another server of the account asks for the backup kept on this one, and waits. */
    val copyAsked: CopyAsked? = null,
)

/** `label` is the server that asks, and `replaces` the one whose backup is asked for. */
@Serializable
data class CopyAsked(
    val id: String,
    val label: String = "",
    val replaces: String = "",
)

@Serializable
data class Arrival(
    val id: String,
    /** What the device says it is, its system last. */
    val device: String,
    val near: String? = null,
)

@Serializable
data class Group(
    val id: String,
    val name: String = "",
    val agentIds: List<String> = emptyList(),
)

/** A folder of conversations. */
@Serializable
data class Folder(
    val id: String,
    val projectId: String = "",
    val name: String = "",
)

@Serializable
data class RunStep(
    val agentId: String? = null,
    val task: String = "",
    val title: String? = null,
    val wait: Boolean = false,
    val state: String = "next",
    val ways: List<Way> = emptyList(),
    /** How long it took, once it ran. */
    val tookMs: Long? = null,
)

/** From a step of a flow to a later one, by its position from 0. */
@Serializable
data class Way(
    val to: Int,
    @SerialName("if") val condition: String? = null,
)

@Serializable
data class FlowRun(
    val id: String,
    val flowId: String = "",
    val conversationId: String,
    val name: String = "",
    val state: String = "running",
    val step: Int = 0,
    val waiting: Boolean = false,
    val paused: Boolean = false,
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
    /** Who wrote it, when it was one of the people and not the owner. */
    val by: String? = null,
    /** What the bot changed of how things are, which the person can take back. */
    val adjustments: List<Adjustment> = emptyList(),
    /** What a form opened by a link brought, shown as a card. */
    val form: ArrivedForm? = null,
    /** The pieces of answers this message of the person is about. */
    val quotes: List<Quote> = emptyList(),
    /** What a bot put under its answer. */
    val card: AnswerCard? = null,
)

@Serializable
data class Quote(
    val messageId: String,
    val piece: String,
)

/** Of the cards a bot puts under an answer, only the one the phone alone can act on is read. */
@Serializable
data class AnswerCard(
    val widget: OfferedWidget? = null,
)

/** A widget of the first screen of the phone that a bot proposes, with what it would say today. */
@Serializable
data class OfferedWidget(
    val kind: String,
    val title: String = "",
    val text: String = "",
)

@Serializable
data class FormAnswer(
    val label: String = "",
    val kind: String = "",
    val value: String = "",
)

@Serializable
data class ArrivedForm(
    val title: String = "",
    val from: String? = null,
    val agentId: String = "",
    val answers: List<FormAnswer> = emptyList(),
)

@Serializable
data class Attachment(
    val id: String,
    val name: String,
    val bytes: Long = 0,
    val kind: String = "other",
    /** The message that is this recording written down. */
    val saidIn: String? = null,
    /** The message it went with. */
    val messageId: String? = null,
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
    /** The ended calls, the oldest first. */
    val calls: List<CallRecord> = emptyList(),
    /** The one marked or going on, and the ended ones, the oldest first. */
    val meetings: List<Meeting> = emptyList(),
    /** The services offered to this person, waiting to be linked. */
    val serviceOffers: List<ServiceOffer> = emptyList(),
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
    /** The bot changed files in it. */
    val files: Boolean = false,
)

/** After days with nobody there, whether the routines go on. */
@Serializable
data class Away(
    val days: Int,
    val routines: Int,
    val pausesAt: Long = 0,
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
    val away: Away? = null,
    /** What makes their week a good one: nothing until they choose. */
    val week: List<WeekNumber> = emptyList(),
)

/** `done` is absent while there is nothing to count by. Money is in cents of `currency`. */
@Serializable
data class WeekNumber(
    val label: String,
    val done: Long? = null,
    val of: Long = 0,
    val currency: String? = null,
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
    val markdown: String = "",
    val minutes: Int = 0,
    val why: String? = null,
)
