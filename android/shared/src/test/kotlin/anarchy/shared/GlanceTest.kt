// What each widget shows: with no bot, before the choice, of another server or person, and with what
// was pressed and has not got there yet.
package anarchy.shared

import anarchy.shared.contract.Agent
import anarchy.shared.contract.Item
import anarchy.shared.contract.Me
import anarchy.shared.contract.Workspace
import anarchy.shared.generated.EnWords
import anarchy.shared.generated.PtWords
import anarchy.shared.generated.Words
import anarchy.shared.glance.Act
import anarchy.shared.glance.Choice
import anarchy.shared.glance.Deed
import anarchy.shared.glance.Fetched
import anarchy.shared.glance.Glance
import anarchy.shared.glance.Input
import anarchy.shared.glance.Pending
import anarchy.shared.glance.Scene
import anarchy.shared.glance.Tap
import anarchy.shared.glance.sceneOf
import anarchy.shared.state.TeamState
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.time.LocalDateTime
import java.time.ZoneOffset

private const val SERVER = "https://casa.example"
private const val PERSON = "owner"

private val NOW = LocalDateTime.parse("2026-12-23T09:40").toInstant(ZoneOffset.UTC).toEpochMilli()

private fun team(vararg bots: String) =
    TeamState(
        workspace = Workspace(me = Me(id = PERSON), agents = bots.map { Agent(id = it, name = it.replaceFirstChar(Char::uppercase)) }),
    )

private fun item(
    id: String,
    kind: String,
    title: String,
    data: Map<String, JsonPrimitive> = emptyMap(),
    day: String? = "2026-12-23",
) = Item(id = id, kind = kind, title = title, day = day, data = JsonObject(data), version = 1)

private fun input(
    team: TeamState? = team("nina"),
    choice: Choice? = Choice(SERVER, PERSON, "nina"),
    items: List<Item> = emptyList(),
    pressed: List<Act> = emptyList(),
    words: Words = PtWords,
    server: String = SERVER,
) = Input(
    words = words,
    team = team,
    choice = choice,
    server = server,
    fetched = Fetched(SERVER, PERSON, items.groupBy { it.kind }, at = NOW),
    pending = pressed.map { Pending(SERVER, PERSON, it, NOW) },
    now = NOW,
    zone = ZoneOffset.UTC,
)

private inline fun <reified T : Scene> scene(
    widget: Glance,
    input: Input,
): T {
    val made = sceneOf(widget, input)
    assertTrue("$widget showed $made", made is T)
    return made as T
}

class GlanceTest {
    @Test
    fun withNoBotEveryWidgetThatNeedsOneAsksForTheFirst() {
        for (widget in Glance.entries.filter { it.needsBot }) {
            val note = scene<Scene.Note>(widget, input(team(), choice = null))
            assertEquals(PtWords.app_noBotsTitle, note.title)
            assertEquals(Tap.Open("#/novo-bot"), note.tap)
        }
    }

    @Test
    fun noBotIsEverChosenForThePerson() {
        for (widget in Glance.entries.filter { it.asks }) {
            assertEquals(Tap.Choose, scene<Scene.Note>(widget, input(choice = null)).tap)
        }
    }

    @Test
    fun theChoiceMadeInAnotherServerOrByAnotherPersonSaysNothing() {
        for (other in listOf(Choice("https://other.example", PERSON, "nina"), Choice(SERVER, "someone", "nina"))) {
            assertEquals(Tap.Choose, scene<Scene.Note>(Glance.Bot, input(choice = other)).tap)
        }
    }

    @Test
    fun whatWasReadOfAnotherServerIsNotShown() {
        val tasks = listOf(item("t", "task", "Ligar para o banco"))
        val elsewhere = scene<Scene.Tasks>(Glance.Tasks, input(items = tasks, server = "https://other.example"))
        assertTrue(elsewhere.tasks.isEmpty())
    }

    @Test
    fun leavingShowsNothingOfTheServer() {
        for (widget in Glance.entries) {
            assertEquals(PtWords.app_enterNote, scene<Scene.Note>(widget, input(team = null)).note)
        }
    }

    @Test
    fun aDoseTakenShowsAtOnce() {
        val times = JsonArray(listOf(JsonPrimitive("08:00"), JsonPrimitive("22:00")))
        val medicine = item("m", "medicine", "Vitamina D", day = null).copy(data = JsonObject(mapOf("times" to times)))
        val before = scene<Scene.Medicine>(Glance.Medicine, input(items = listOf(medicine)))
        assertEquals("Agora, 8:00", before.time)
        val act = (before.take?.tap as Tap.Do).act
        assertEquals("08:00", act.at)
        val after = scene<Scene.Medicine>(Glance.Medicine, input(items = listOf(medicine), pressed = listOf(act)))
        assertEquals("Hoje, 22:00", after.time)
    }

    @Test
    fun aBillPutOffOrPaidLeavesAndItsValueIsHiddenUnlessAsked() {
        val bill =
            item("b", "bill", "Conta de luz").copy(
                data =
                    JsonObject(
                        mapOf("amount" to JsonObject(mapOf("cents" to JsonPrimitive(14890), "currency" to JsonPrimitive("BRL")))),
                    ),
            )
        val choice = Choice(SERVER, PERSON)
        val shown = scene<Scene.Bill>(Glance.Bill, input(choice = choice, items = listOf(bill)))
        assertEquals("—", shown.amount)
        assertTrue(
            scene<Scene.Bill>(Glance.Bill, input(choice = choice.copy(money = true), items = listOf(bill))).amount.contains("148,90"),
        )
        for (deed in listOf(Deed.Later, Deed.Done)) {
            val pressed = listOf(Act(deed, "b", "bill", 1))
            scene<Scene.Note>(Glance.Bill, input(choice = choice, items = listOf(bill), pressed = pressed))
        }
    }

    @Test
    fun whatTheMenuLacksIsPutOnTheListOnce() {
        val meal =
            item("d", "meal", "Frango assado").copy(
                data = JsonObject(mapOf("ingredients" to JsonArray(listOf(JsonPrimitive("batata"))))),
            )
        val before = scene<Scene.Dinner>(Glance.Menu, input(items = listOf(meal)))
        val act = (before.add?.tap as Tap.Do).act
        val after = scene<Scene.Dinner>(Glance.Menu, input(items = listOf(meal), pressed = listOf(act)))
        assertNull(after.add)
        val list = scene<Scene.Shopping>(Glance.Shopping, input(items = listOf(meal), pressed = listOf(act)))
        assertEquals(listOf("Batata"), list.rows.map { it.title })
        assertNull("one on its way has nothing to mark", list.rows.single().tap)
    }

    @Test
    fun aTaskMarkedShowsAtOnceAndOldNewsSaysSinceWhen() {
        val task = item("t", "task", "Ligar para o banco")
        val act = Act(Deed.Done, "t", "task", 1)
        val tasks = scene<Scene.Tasks>(Glance.Tasks, input(items = listOf(task), pressed = listOf(act), words = EnWords))
        assertTrue(tasks.tasks.single().done)
        assertEquals("1 of 1", tasks.count)
        assertNull(tasks.since)
        val old =
            Input(EnWords, team("nina"), null, SERVER, Fetched(SERVER, PERSON, at = 1), emptyList(), NOW, ZoneOffset.UTC)
        assertNotNull(sceneOf(Glance.Tasks, old).since)
    }
}
