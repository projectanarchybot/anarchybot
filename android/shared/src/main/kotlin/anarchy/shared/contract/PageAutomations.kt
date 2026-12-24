// The automations and the flows, as their pages read them (crates/server: automations and flows).
package anarchy.shared.contract

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonObject

/**
 * A step of an automation or of a flow. In a flow one without a bot is of the person, and one still
 * to be chosen has an empty one. Without `ways`, on to the step after it.
 */
@Serializable
data class PathStep(
    val agentId: String? = null,
    val task: String = "",
    /** The person is asked before it begins. */
    val wait: Boolean = false,
    val title: String? = null,
    val ways: List<Way>? = null,
)

@Serializable
data class Flow(
    val id: String,
    val name: String = "",
    val steps: List<PathStep> = emptyList(),
    /** A bot proposed it: it does not run until the person accepts it. */
    val proposed: Boolean = false,
)

/** `kind` is `sentence`, with `text`, or `compare`, with `field`, `op` and `value`. */
@Serializable
data class Condition(
    val kind: String,
    val text: String = "",
    val field: String = "",
    val op: String = "",
    val value: String = "",
)

@Serializable
data class AutomationRun(
    val at: Long,
    val state: String,
    val conversationId: String? = null,
    /** Why one that failed did. */
    val reason: String? = null,
)

/** As the server keeps it: only the plan of it is sent back. */
@Serializable
data class Automation(
    val id: String,
    val name: String = "",
    val event: String = "",
    /** What the event must carry. */
    @SerialName("with") val filters: Map<String, String> = emptyMap(),
    val onlyIf: Condition? = null,
    /** With it, the run is for what did not happen by a day. Kept as it came: the page of the web is where it is chosen. */
    val missing: JsonObject? = null,
    /** How long what comes is waited for, kept as it came. */
    val gather: String? = null,
    val steps: List<PathStep> = emptyList(),
    /** `always`, `outside` or `never`. */
    val ask: String = "outside",
    val on: Boolean = true,
    /** A bot proposed it and it waits to be turned on. */
    val proposed: Boolean = false,
    /** The name of the routine that turns off when this one is turned on. */
    val replaces: String? = null,
    /** Why it turned itself off. */
    val off: String? = null,
    val times: Int = 0,
    val lastAt: Long? = null,
    /** The latest first. */
    val runs: List<AutomationRun> = emptyList(),
)
