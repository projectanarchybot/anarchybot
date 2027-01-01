// What was made on the web and this app does not edit, or does not know, must come out of the phone as it
// went in: opening and saving is no way to lose it.
package anarchy.shared

import anarchy.shared.contract.Automation
import anarchy.shared.contract.Flow
import anarchy.shared.contract.PageCommands
import anarchy.shared.contract.PathStep
import anarchy.shared.contract.Routine
import anarchy.shared.contract.SendBack
import anarchy.shared.contract.Way
import anarchy.shared.contract.Wire
import anarchy.shared.state.Write
import anarchy.shared.state.edited
import anarchy.shared.things.addStep
import anarchy.shared.things.planOf
import anarchy.shared.things.removeStep
import anarchy.shared.things.spelled
import anarchy.shared.things.stepsOf
import anarchy.shared.things.swapSteps
import anarchy.shared.things.written
import kotlinx.serialization.KSerializer
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** Read from the server, then through the text a form keeps while it is open, and back. */
private fun <T> kept(
    serializer: KSerializer<T>,
    said: String,
): T = Wire.decodeFromString(serializer, Wire.encodeToString(serializer, Wire.decodeFromString(serializer, said)))

private fun json(said: String): JsonElement = Wire.parseToJsonElement(said)

/** That each of `expected` is in what is sent, just as it came. */
private fun assertSent(
    expected: String,
    sent: JsonObject,
) {
    json(expected).jsonObject.forEach { (name, value) -> assertEquals(name, value, sent[name]) }
}

private fun threeSteps(): List<PathStep> =
    spelled(listOf(PathStep("a"), PathStep("b"), PathStep("c", back = SendBack(1, 2))))

class KeptTest {
    // It catches the model and the time limit a routine was given on the web being dropped by a save here.
    @Test
    fun aRoutineKeepsWhatThisPhoneDoesNotEdit() {
        val only =
            """{"maxMinutes":20,"model":{"engine":"claude","model":"m","effort":"high"},"perDay":3,"remember":true,
               "also":["nina"],"missed":"skip","overlap":"together"}"""
        val routine =
            kept(
                Routine.serializer(),
                """{"id":"r","name":"Resumo","agentId":"lia","task":"t","on":true,"zone":"UTC","where":"same",
                   "when":{"kind":"clock","days":[1],"at":"09:00"},${only.trim().removePrefix("{")}""",
            )

        assertSent(only, planOf(routine))
    }

    // It catches a kind of rule this app is too old for being sent back with nothing but its name.
    @Test
    fun aRuleOfAnUnknownKindGoesBackAsItCame() {
        val rule = """{"kind":"sunrise","offset":15,"days":[6,7]}"""
        val routine = kept(Routine.serializer(), """{"id":"r","when":$rule}""")

        assertEquals(json(rule), planOf(routine)["when"])
    }

    // It catches a field a newer server gives a routine being dropped, and what only the server tells being sent.
    @Test
    fun aRoutineKeepsAFieldThisAppHasNoNameFor() {
        val routine =
            kept(
                Routine.serializer(),
                """{"id":"r","when":{"kind":"call"},"quietHours":{"from":"22:00"},
                   "projectId":"p","conversationId":"c","learned":{"on":true},"flowPaused":true,"skippedAt":1,"skippedBusy":true}""",
            )
        val sent = planOf(routine)

        assertSent("""{"quietHours":{"from":"22:00"}}""", sent)
        listOf("projectId", "conversationId", "learned", "flowPaused", "skippedAt", "skippedBusy", "runs", "rest").forEach {
            assertNull(it, sent[it])
        }
    }

    // It catches a condition, an event or a field of a newer server losing what it says on the way back.
    @Test
    fun anAutomationWithBlocksThisPhoneDoesNotKnowLosesNothing() {
        val unknown =
            """{"event":"door_opened","with":{"door":"front"},"gather":"week","onlyIf":{"kind":"weather","above":20},
               "quietHours":{"from":"22:00"}}"""
        val automation =
            kept(
                Automation.serializer(),
                """{"id":"a","name":"n","ask":"outside","on":true,"projectId":"p","conversationId":"c",
                   "steps":[{"agentId":"lia","task":"t","wait":false}],${unknown.trim().removePrefix("{")}""",
            )
        val sent = planOf(automation)

        assertSent(unknown, sent)
        assertNull(sent["projectId"])
        assertNull(sent["conversationId"])
    }

    // It catches the two known conditions gaining or losing a field on the way back.
    @Test
    fun aKnownConditionIsSentAsTheServerReadsIt() {
        listOf(
            """{"kind":"sentence","text":""}""",
            """{"kind":"compare","field":"from","op":"has","value":""}""",
        ).forEach { condition ->
            val automation = kept(Automation.serializer(), """{"id":"a","onlyIf":$condition}""")

            assertEquals(json(condition), planOf(automation)["onlyIf"])
        }
    }

    // It catches the sending back, the time limit of a step and what a failed step does being wiped by a save here.
    @Test
    fun aFlowKeepsWhatOnlyTheWebEdits() {
        val flow =
            kept(
                Flow.serializer(),
                """{"id":"f","projectId":"p","paused":true,"name":"n","onFail":{"retries":2,"hand":true},"quietHours":1,
                   "steps":[{"agentId":"lia","task":"a","wait":false},
                   {"agentId":"nina","task":"b","wait":false,"back":{"to":0,"times":2},"deadline":{"minutes":30,"then":"tell"}}]}""",
            )

        val put = PageCommands.putFlow(flow, stepsOf(written(spelled(flow.steps))))

        assertSent("""{"onFail":{"retries":2,"hand":true},"quietHours":1}""", put.fields)
        assertSent(
            """{"back":{"to":0,"times":2},"deadline":{"minutes":30,"then":"tell"}}""",
            put.fields
                .getValue("steps")
                .jsonArray
                .last()
                .jsonObject,
        )
        assertNull(put.fields["projectId"])
        assertNull(put.fields["paused"])
        // And what the page shows before the server answers has it too.
        assertEquals(flow.onFail, listOf(flow).edited(listOf(Write(put))).single().onFail)
    }

    // It catches a step sending back to the wrong one, or to none, after the steps move around it.
    @Test
    fun whatIsSentBackFollowsItsStep() {
        assertEquals(SendBack(2, 2), addStep(threeSteps(), 0, PathStep("d"))[3].back)
        assertEquals(SendBack(0, 2), removeStep(threeSteps(), 0)[1].back)
        assertNull(removeStep(threeSteps(), 1)[1].back)
        // The one it went back to moved to the front, and it still comes after it.
        assertEquals(SendBack(0, 2), swapSteps(threeSteps(), 0, 1)[2].back)
    }

    // It catches a step of the person, or one that no longer comes after where it goes back to, being refused.
    @Test
    fun whatHasNoPlaceLeftIsNotSent() {
        val deadline = json("""{"minutes":5}""").jsonObject
        val yours = threeSteps().toMutableList().also { it[2] = it[2].copy(agentId = null, deadline = deadline) }

        assertNull(written(yours)[2].back)
        assertNull(written(yours)[2].deadline)
        // The third became the first: there is nothing before it.
        assertNull(written(swapSteps(threeSteps(), 2, 0))[0].back)
    }

    // It catches taking a step out of a flow of five at once cutting the ways past the third.
    @Test
    fun takingAStepOutKeepsEveryWayOfThoseTakenAtOnce() {
        val steps =
            List(7) { at ->
                val ways =
                    when (at) {
                        0 -> (1..5).map { Way(it) }
                        6 -> emptyList()
                        else -> listOf(Way(6))
                    }
                PathStep("bot$at", ways = ways)
            }

        assertEquals(5, removeStep(steps, 5)[0].ways?.size)
    }
}
