// The routines and what the bots left for later, as their page reads them (crates/server: routines).
package anarchy.shared.contract

import kotlinx.serialization.ExperimentalSerializationApi
import kotlinx.serialization.KeepGeneratedSerializer
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonObject

/** `kind` is `clock`, `every` or `call`; `at` is `HH:MM`, and the days go from Monday, 1. */
@OptIn(ExperimentalSerializationApi::class)
@KeepGeneratedSerializer
@Serializable(with = KeptWhen::class)
data class When(
    val kind: String,
    val days: List<Int> = emptyList(),
    val at: String = "",
    /** More hours of the same days, sent back as they came. */
    val also: List<String> = emptyList(),
    val monthDay: Int? = null,
    /** With `monthDay`, once a year, in this month. */
    val month: Int? = null,
    val minutes: Int = 0,
    /** Of `every`, with `to`: it runs only between these, on the `days` a window begins on. */
    val from: String? = null,
    val to: String? = null,
    val rest: JsonObject = JsonObject(emptyMap()),
)

@OptIn(ExperimentalSerializationApi::class)
object KeptWhen : KeepingRest<When>(When.generatedSerializer())

@Serializable
data class Check(
    val `when`: String,
    val of: String = "",
)

@Serializable
data class Price(
    val cents: Long,
    val currency: String,
)

@Serializable
data class Watch(
    val kind: String,
    val lookFor: String? = null,
    val below: Price? = null,
    val subject: String? = null,
    val detail: String? = null,
)

@Serializable
data class WatchState(
    val price: Price? = null,
    val looked: Long? = null,
    val changed: Long? = null,
    val trouble: String? = null,
)

@Serializable
data class Run(
    val at: Long,
    val status: String,
    val tookMs: Long? = null,
    val conversationId: String = "",
    val messageId: String = "",
    val quiet: Boolean = false,
)

/** What the person decides of it goes back as it came; the rest the server alone knows. */
@OptIn(ExperimentalSerializationApi::class)
@KeepGeneratedSerializer
@Serializable(with = KeptRoutine::class)
data class Routine(
    val id: String,
    val name: String = "",
    val agentId: String = "",
    val flowId: String? = null,
    val task: String = "",
    val on: Boolean = true,
    val `when`: When,
    val zone: String = "",
    val where: String = "same",
    val until: String? = null,
    val onlyNews: Boolean = false,
    val ring: Boolean = false,
    val check: Check? = null,
    val watch: Watch? = null,
    /** The other bots that do it too. */
    val also: List<String> = emptyList(),
    val missed: String? = null,
    val remember: Boolean = false,
    val perDay: Int? = null,
    /** What it does while the run before is still going; absent waits. */
    val overlap: String? = null,
    val next: Long? = null,
    /** Why it turned itself off. */
    val off: String? = null,
    val state: WatchState? = null,
    /** The latest first. */
    val runs: List<Run> = emptyList(),
    /** Chosen on the web and sent back as they came: the model of its runs and the minutes one may take. */
    val model: JsonObject? = null,
    val maxMinutes: Int? = null,
    val rest: JsonObject = JsonObject(emptyMap()),
)

@OptIn(ExperimentalSerializationApi::class)
object KeptRoutine : KeepingRest<Routine>(Routine.generatedSerializer())

/** The routines or the automations; `public` says whether what is called reaches this server from outside. */
@Serializable
data class Listed<T>(
    val list: List<T> = emptyList(),
    val public: Boolean = false,
    /** What of the person's an automation can listen to. */
    val watches: List<OwnThing> = emptyList(),
    val places: List<OwnThing> = emptyList(),
)

/** A page or price being watched (`kind`), or a place the person marked. */
@Serializable
data class OwnThing(
    val id: String,
    val name: String = "",
    val kind: String = "",
)

/** What a bot is still to come back to. Without `when`, it returns at `until`. */
@Serializable
data class Wait(
    val id: String,
    val conversationId: String = "",
    val agentId: String = "",
    val `when`: String? = null,
    val of: String = "",
    val note: String = "",
    val until: Long = 0,
)
