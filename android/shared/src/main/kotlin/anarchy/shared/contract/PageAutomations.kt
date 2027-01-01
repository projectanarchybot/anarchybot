// The automations and the flows, as their pages read them (crates/server: automations and flows).
package anarchy.shared.contract

import kotlinx.serialization.ExperimentalSerializationApi
import kotlinx.serialization.KeepGeneratedSerializer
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
    /** Chosen on the web and not edited here: where it sends back to, and how long it may take. */
    val back: SendBack? = null,
    val deadline: JsonObject? = null,
)

/** From a step to an earlier one, by its position, to be done again at most `times`. */
@Serializable
data class SendBack(
    val to: Int,
    val times: Int,
)

@OptIn(ExperimentalSerializationApi::class)
@KeepGeneratedSerializer
@Serializable(with = KeptFlow::class)
data class Flow(
    val id: String,
    val name: String = "",
    val steps: List<PathStep> = emptyList(),
    /** A bot proposed it: it does not run until the person accepts it. */
    val proposed: Boolean = false,
    /** What is done when a step fails, chosen on the web: a save without it would clear it. */
    val onFail: JsonObject? = null,
    val rest: JsonObject = JsonObject(emptyMap()),
)

@OptIn(ExperimentalSerializationApi::class)
object KeptFlow : KeepingRest<Flow>(Flow.generatedSerializer())

/** `kind` is `sentence`, with `text`, or `compare`, with `field`, `op` and `value`. */
@OptIn(ExperimentalSerializationApi::class)
@KeepGeneratedSerializer
@Serializable(with = KeptCondition::class)
data class Condition(
    val kind: String,
    val text: String = "",
    val field: String = "",
    val op: String = "",
    val value: String = "",
    val rest: JsonObject = JsonObject(emptyMap()),
)

@OptIn(ExperimentalSerializationApi::class)
object KeptCondition : KeepingRest<Condition>(Condition.generatedSerializer())

/** The day by which something has to happen: of a week, 1 is Monday; without `hour`, the end of it. */
@Serializable
data class Missing(
    val every: String,
    val day: Int,
    val hour: Int? = null,
)

/** What a plan would have done with the events of the last 30 days. */
@Serializable
data class AutomationPast(
    val total: Int = 0,
    val would: Int = 0,
    /** What a bot would have had to judge. */
    val maybe: Int = 0,
    val since: Long? = null,
    /** The latest first. */
    val entries: List<PastEntry> = emptyList(),
)

/** `verdict` is `would`, `maybe` or `no`. */
@Serializable
data class PastEntry(
    val at: Long,
    val title: String = "",
    val verdict: String = "no",
)

/** One thing a run did; `back` is as in what the bots did, or `changed`. */
@Serializable
data class RunEntry(
    val id: String,
    val kind: String = "",
    val title: String = "",
    val itemKind: String? = null,
    val list: String? = null,
    val amount: Price? = null,
    val back: String = "never",
)

@Serializable
data class RunBack(
    val seq: Long,
    val undoneAt: Long? = null,
    val entries: List<RunEntry> = emptyList(),
)

@Serializable
data class AutomationRun(
    /** Its number, by which it is taken back. */
    val seq: Long = 0,
    val undoneAt: Long? = null,
    val at: Long,
    val state: String,
    val conversationId: String? = null,
    /** Why one that failed did. */
    val reason: String? = null,
)

/** As the server keeps it: only the plan of it is sent back. */
@OptIn(ExperimentalSerializationApi::class)
@KeepGeneratedSerializer
@Serializable(with = KeptAutomation::class)
data class Automation(
    val id: String,
    val name: String = "",
    val event: String = "",
    /** What the event must carry. */
    @SerialName("with") val filters: Map<String, String> = emptyMap(),
    val onlyIf: Condition? = null,
    /** With it, the run is for what did not happen by a day. */
    val missing: Missing? = null,
    /** How long what comes is waited for, to run once with all of it: `tenMinutes`, `hour` or `day`. */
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
    val rest: JsonObject = JsonObject(emptyMap()),
)

@OptIn(ExperimentalSerializationApi::class)
object KeptAutomation : KeepingRest<Automation>(Automation.generatedSerializer())
