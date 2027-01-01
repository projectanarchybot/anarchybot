// What an automation and a flow are made of before the server has them (web/src/automations/plan.ts
// and web/src/flows).
package anarchy.shared.things

import anarchy.shared.contract.Automation
import anarchy.shared.contract.Condition
import anarchy.shared.contract.PathStep
import anarchy.shared.contract.Way
import anarchy.shared.contract.putRest
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.add
import kotlinx.serialization.json.addJsonObject
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonObject

/** What each event may be asked to carry, the server's table. The first is part of its sentence from the start. */
val EVENT_FIELDS =
    mapOf(
        "mail_arrived" to listOf("from", "subject", "account"),
        "file_arrived" to listOf("type"),
        "item_made" to listOf("kind", "list"),
        "item_done" to listOf("kind", "list"),
        "item_due" to listOf("kind", "list"),
        "item_late" to listOf("kind", "list", "after"),
        "bot_done" to listOf("bot"),
        "bot_failed" to listOf("bot"),
        "bot_waits" to listOf("bot", "after"),
        "quiet" to listOf("after", "bot"),
        "event_soon" to listOf("calendar", "before"),
        "event_changed" to listOf("calendar"),
        "call" to emptyList(),
        "telegram" to emptyList(),
        "page_changed" to listOf("watch"),
        "price_under" to listOf("watch", "under"),
        "spent_over" to listOf("over"),
        "meeting_ended" to emptyList(),
        "place" to listOf("place", "moved"),
        "notice_arrived" to listOf("app", "words"),
    )

/** Whether its not happening can be waited for. */
val MISSABLE =
    setOf(
        "mail_arrived",
        "file_arrived",
        "item_made",
        "item_done",
        "bot_done",
        "event_changed",
        "call",
        "telegram",
        "page_changed",
        "price_under",
        "meeting_ended",
        "place",
    )

/** A new one, of nobody: the person says who does it. */
fun newAutomation(id: String) = Automation(id, event = "mail_arrived", steps = listOf(PathStep(agentId = "")))

/** The ready ones, in the order of their words: what sets each off. */
val AUTOMATION_EXAMPLES: List<Triple<String, String, Map<String, String>>> =
    listOf(
        Triple("telegram", "pink", emptyMap()),
        Triple("event_changed", "violet", emptyMap()),
        Triple("item_made", "blue", mapOf("kind" to "bill")),
    )

fun stepsOf(steps: List<PathStep>): JsonArray =
    buildJsonArray {
        steps.forEach { step ->
            addJsonObject {
                step.agentId?.let { put("agentId", it) }
                step.title?.let { put("title", it) }
                put("task", step.task)
                put("wait", step.wait)
                step.ways?.let { ways -> put("ways", waysOf(ways)) }
                step.back?.let { back ->
                    putJsonObject("back") {
                        put("to", back.to)
                        put("times", back.times)
                    }
                }
                step.deadline?.let { put("deadline", it) }
            }
        }
    }

private fun waysOf(ways: List<Way>): JsonArray =
    buildJsonArray {
        ways.forEach { way ->
            add(
                buildJsonObject {
                    put("to", way.to)
                    way.condition?.let { put("if", it) }
                },
            )
        }
    }

private fun conditionOf(condition: Condition): JsonObject =
    buildJsonObject {
        putRest(condition.rest)
        put("kind", condition.kind)
        // What its kind has is said even when empty; of a newer one, only what came with something.
        val compares = condition.kind == "compare"
        if (condition.kind == "sentence" || condition.text.isNotEmpty()) put("text", condition.text)
        if (compares || condition.field.isNotEmpty()) put("field", condition.field)
        if (compares || condition.op.isNotEmpty()) put("op", condition.op)
        if (compares || condition.value.isNotEmpty()) put("value", condition.value)
    }

/** Of an automation, what the server alone says. */
private val AUTOMATION_TOLD = setOf("projectId", "conversationId")

/** What of an automation the person decides, as it is sent: what is absent is not. */
fun planOf(automation: Automation): JsonObject =
    buildJsonObject {
        putRest(automation.rest, AUTOMATION_TOLD)
        put("id", automation.id)
        put("name", automation.name)
        put("event", automation.event)
        if (automation.filters.isNotEmpty()) {
            putJsonObject("with") { automation.filters.forEach { (field, value) -> put(field, JsonPrimitive(value)) } }
        }
        automation.onlyIf?.let { put("onlyIf", conditionOf(it)) }
        automation.missing?.let { missing ->
            putJsonObject("missing") {
                put("every", missing.every)
                put("day", missing.day)
                missing.hour?.let { put("hour", it) }
            }
        }
        automation.gather?.let { put("gather", it) }
        put("steps", stepsOf(automation.steps))
        put("ask", automation.ask)
        put("on", automation.on)
    }

/** A ready flow: who does each step, a bot the person is asked for or `null` for the person, and the
 * ways of those that do not just go on to the next. */
class FlowExample(
    val color: String,
    val who: List<Boolean>,
    val ways: Map<Int, List<Int>> = emptyMap(),
)

val FLOW_EXAMPLES =
    listOf(
        FlowExample("yellow", listOf(true, true, false, true, true), mapOf(1 to listOf(2, 3), 2 to listOf(4))),
        FlowExample("pink", listOf(true, false, true)),
        FlowExample("blue", listOf(true, true)),
    )

fun sampleSteps(
    example: FlowExample,
    titles: List<String>,
    tasks: List<String>,
    ifs: List<String>,
): List<PathStep> =
    example.who.mapIndexed { at, bot ->
        val to = example.ways[at]
        PathStep(
            agentId = "".takeIf { bot },
            title = titles.getOrNull(at),
            task = tasks.getOrNull(at).orEmpty(),
            ways = to?.mapIndexed { way, next -> Way(next, ifs.getOrNull(way).takeIf { to.size > 1 }) },
        )
    }
