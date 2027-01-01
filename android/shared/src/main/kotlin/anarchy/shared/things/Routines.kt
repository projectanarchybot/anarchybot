// What a routine is made of before the server has it: the ready ones, a new one and what of one is
// sent (web/src/routines/examples.ts, plan.ts and rules.ts).
package anarchy.shared.things

import anarchy.shared.contract.Check
import anarchy.shared.contract.Routine
import anarchy.shared.contract.Watch
import anarchy.shared.contract.When
import anarchy.shared.contract.Wire
import anarchy.shared.contract.putRest
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonObject

private val EVERY_DAY = listOf(1, 2, 3, 4, 5, 6, 7)
private val WORKDAYS = listOf(1, 2, 3, 4, 5)
private const val WATCH_EVERY = 360

private fun clock(
    at: String,
    days: List<Int> = EVERY_DAY,
) = When("clock", days, at)

/** `color` is of the face on its card. */
class RoutineExample(
    val key: String,
    val color: String,
    val at: When,
    val watches: String? = null,
)

val ROUTINE_EXAMPLES =
    listOf(
        RoutineExample("morning", "violet", clock("07:00")),
        RoutineExample("month", "blue", When("clock", at = "18:00", monthDay = 31)),
        RoutineExample("menu", "pink", clock("18:00", listOf(7))),
        RoutineExample("mail", "green", clock("08:00", WORKDAYS)),
        RoutineExample("bills", "blue", clock("12:00")),
        RoutineExample("night", "orange", clock("21:00")),
        RoutineExample("week", "orange", clock("18:00", listOf(7))),
        RoutineExample("meetings", "orange", clock("07:30", WORKDAYS)),
        RoutineExample("news", "yellow", clock("08:00"), "news"),
        RoutineExample("study", "violet", clock("19:00", WORKDAYS)),
        RoutineExample("words", "yellow", clock("09:00")),
    )

/** Where each kind of rule begins, as the form offers it. */
fun startOf(kind: String): When =
    when (kind) {
        "every" -> When("every", minutes = 240)
        "call" -> When("call")
        else -> clock("09:00", WORKDAYS)
    }

/** A new one, of nobody: the person says who does it. */
fun newRoutine(
    id: String,
    zone: String,
) = Routine(id, agentId = "", `when` = startOf("clock"), zone = zone)

/** A new watch of a price, to be given its page. */
fun newWatch(
    id: String,
    zone: String,
) = newRoutine(id, zone).copy(
    `when` = When("every", minutes = WATCH_EVERY),
    onlyNews = true,
    check = Check("page_changed"),
    watch = Watch("price"),
)

/** What can be checked before a routine runs, by the field each one asks. */
val WATCHED =
    mapOf(
        "item_done" to "task",
        "conversation_ended" to "conversation",
        "file_exists" to "file",
        "file_changed" to "file",
        "page_answers" to "page",
        "page_changed" to "page",
    )

/** Of a routine, what the server alone says. */
private val ROUTINE_TOLD = setOf("projectId", "conversationId", "learned", "flowPaused", "skippedAt", "skippedBusy")

private val KINDS = setOf("clock", "every", "call")

private fun whenOf(at: When): JsonObject {
    // Of a newer server: as it came.
    if (at.kind !in KINDS) return Wire.encodeToJsonElement(When.serializer(), at).jsonObject
    return buildJsonObject {
        putRest(at.rest)
        put("kind", at.kind)
        if (at.kind == "every") {
            put("minutes", at.minutes)
            at.from?.let { put("from", it) }
            at.to?.let { put("to", it) }
            if (at.days.isNotEmpty()) put("days", JsonArray(at.days.map(::JsonPrimitive)))
        }
        if (at.kind != "clock") return@buildJsonObject
        put("days", JsonArray(at.days.map(::JsonPrimitive)))
        put("at", at.at)
        if (at.also.isNotEmpty()) put("also", JsonArray(at.also.map(::JsonPrimitive)))
        at.monthDay?.let { put("monthDay", it) }
        at.month?.let { put("month", it) }
    }
}

/** What of a routine the person decides, as it is sent: what is absent is not. */
fun planOf(routine: Routine): JsonObject =
    buildJsonObject {
        putRest(routine.rest, ROUTINE_TOLD)
        put("id", routine.id)
        put("name", routine.name)
        put("agentId", routine.agentId)
        routine.flowId?.let { put("flowId", it) }
        put("task", routine.task)
        put("on", routine.on)
        put("when", whenOf(routine.`when`))
        put("zone", routine.zone)
        put("where", routine.where)
        routine.until?.let { put("until", it) }
        if (routine.onlyNews) put("onlyNews", true)
        if (routine.ring) put("ring", true)
        if (routine.also.isNotEmpty()) put("also", JsonArray(routine.also.map(::JsonPrimitive)))
        routine.missed?.let { put("missed", it) }
        if (routine.remember) put("remember", true)
        routine.perDay?.let { put("perDay", it) }
        routine.overlap?.let { put("overlap", it) }
        routine.model?.let { put("model", it) }
        routine.maxMinutes?.let { put("maxMinutes", it) }
        routine.check?.let {
            putJsonObject("check") {
                put("when", it.`when`)
                put("of", it.of)
            }
        }
        routine.watch?.let { watch ->
            putJsonObject("watch") {
                put("kind", watch.kind)
                watch.lookFor?.let { put("lookFor", it) }
                watch.below?.let {
                    putJsonObject("below") {
                        put("cents", it.cents)
                        put("currency", it.currency)
                    }
                }
                watch.subject?.let { put("subject", it) }
                watch.detail?.let { put("detail", it) }
            }
        }
    }
