// What the bots run and keep for the person: routines, automations, e-mail, the accounts they work
// with, meetings and the care of the server.
package anarchy.shared.contract

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonElement

@Serializable
data class Routine(
    val id: String,
    val name: String = "",
    val agentId: String = "",
    val on: Boolean = false,
    /** When it runs next. */
    val next: Long? = null,
    val `when`: When = When(),
    /** What a watch looks at. The app only needs to know that it is one. */
    val watch: JsonElement? = null,
    /** The latest first. */
    val runs: List<Run> = emptyList(),
)

/** `kind` is `clock`, `every` or `call`; `at` is `HH:MM`. */
@Serializable
data class When(
    val kind: String = "",
    val at: String = "",
    /** Of one that runs on a day of the month. */
    val monthDay: Int? = null,
)

@Serializable
data class Run(
    val at: Long,
    val status: String,
    val conversationId: String = "",
    /** It found nothing to tell. */
    val quiet: Boolean = false,
)

@Serializable
data class Automation(
    val id: String,
    val name: String = "",
    val on: Boolean = false,
)

/** The list a command of routines or automations answers with. */
@Serializable
data class Listed<T>(
    val list: List<T> = emptyList(),
)

@Serializable
data class Address(
    val name: String? = null,
    val address: String = "",
)

@Serializable
data class MailHead(
    val id: String,
    val from: Address? = null,
    val subject: String = "",
    val at: Long = 0,
    val seen: Boolean = false,
    val newsletter: Boolean = false,
)

@Serializable
data class MailList(
    val messages: List<MailHead> = emptyList(),
)

/** A message a bot wrote, that goes nowhere before the person says so. */
@Serializable
data class MailDraft(
    val id: String,
    val subject: String = "",
    val text: String = "",
    val agentId: String? = null,
    val conversationId: String? = null,
    val changedAt: Long = 0,
)

@Serializable
data class Window(
    val usedPercent: Double? = null,
    val resetsAt: Long? = null,
)

@Serializable
data class AccountLimit(
    val id: String,
    val engine: String? = null,
    val name: String = "",
    val inUse: Boolean = false,
    val windows: List<Window> = emptyList(),
)

@Serializable
data class Trouble(
    val kind: String,
    val name: String? = null,
)

/** How many things of the server are in order, and each that is not. */
@Serializable
data class Checkup(
    val ok: Int = 0,
    val problems: List<Trouble> = emptyList(),
)

/** A code that brings another device in, once. */
@Serializable
data class Pairing(
    val code: String,
)

@Serializable
data class Point(
    val id: String,
    /** `decided`, `task` or `open`, which only the person can decide. */
    val kind: String,
    val text: String = "",
    val agentId: String? = null,
    val options: List<String> = emptyList(),
)

@Serializable
data class Meeting(
    val id: String,
    val title: String = "",
    val state: String = "",
    val speaker: String? = null,
    val points: List<Point> = emptyList(),
    val endedAt: Long? = null,
)
