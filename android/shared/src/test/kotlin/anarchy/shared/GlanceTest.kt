// What each widget shows: with no bot, before the choice, of another server or person, and with what
// was pressed and has not got there yet.
package anarchy.shared

import anarchy.shared.contract.Agent
import anarchy.shared.contract.ConversationSummary
import anarchy.shared.contract.Item
import anarchy.shared.contract.Me
import anarchy.shared.contract.Piece
import anarchy.shared.contract.Routine
import anarchy.shared.contract.Run
import anarchy.shared.contract.WeekNumber
import anarchy.shared.contract.When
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
import anarchy.shared.glance.Spent
import anarchy.shared.glance.Tap
import anarchy.shared.glance.sceneOf
import anarchy.shared.state.TeamState
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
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
    fetched: Fetched = Fetched(SERVER, PERSON, items.groupBy { it.kind }, at = NOW),
) = Input(
    words = words,
    team = team,
    choice = choice,
    server = server,
    fetched = fetched,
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

private val WITH_MONEY = Choice(SERVER, PERSON, money = true)

private fun read(
    at: Long = NOW,
    spent: Spent? = null,
    week: List<WeekNumber>? = null,
    routines: List<Routine>? = null,
    heard: List<Piece> = emptyList(),
) = Fetched(SERVER, PERSON, at = at, spent = spent, week = week, routines = routines, heard = heard)

private fun spent(
    total: Long,
    ceiling: Long? = null,
    month: String = "2026-12",
) = Spent("BRL", total, ceiling, month)

private const val DAY_MS = 24 * 60 * 60 * 1000L

private fun routine(
    id: String = "r",
    agent: String = "nina",
    at: String = "07:00",
    ran: Long? = NOW - 2 * 60 * 60 * 1000L,
) = Routine(
    id,
    "Bom dia",
    agent,
    on = true,
    `when` = When("clock", at = at),
    runs = listOfNotNull(ran?.let { Run(it, "done", conversationId = "c") }),
)

/** The team with what the routine wrote as the latest of its conversation. */
private fun told(latest: String) =
    team("nina").let {
        it.copy(workspace = it.workspace?.copy(conversations = listOf(ConversationSummary("c", latest = latest))))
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

    @Test
    fun theMonthSaysItsTotalAndItsCeilingOnlyWhenThereIsOne() {
        fun shown(
            spent: Spent,
            choice: Choice = WITH_MONEY,
        ) = scene<Scene.Money>(Glance.Money, input(choice = choice, fetched = read(spent = spent)))
        val none = shown(spent(124_000))
        assertTrue(none.amount.contains("1.240"))
        assertEquals("", none.note)
        assertNull(none.part)
        val under = shown(spent(124_000, 200_000))
        assertTrue(under.note.startsWith("de "))
        assertEquals(0.62f, under.part)
        assertFalse(under.over)
        val over = shown(spent(250_000, 200_000))
        assertTrue(over.note.startsWith("Passou de "))
        assertEquals(1f, over.part)
        assertTrue(over.over)
        assertTrue(shown(spent(0)).amount.contains("0"))
        val hidden = shown(spent(250_000, 200_000), Choice(SERVER, PERSON))
        assertEquals("—", hidden.amount)
        assertEquals("", hidden.note)
        assertNull(hidden.part)
        assertEquals("—", shown(spent(5, month = "2026-11")).amount)
    }

    @Test
    fun theWeekShowsUpToThreeNumbersAndAsksForThemWithNone() {
        fun shown(vararg numbers: WeekNumber) = sceneOf(Glance.Week, input(choice = WITH_MONEY, fetched = read(week = numbers.toList())))
        val training = WeekNumber("Treinos", 2, 3)
        val nights = WeekNumber("Noites com 7 horas", of = 6)
        val outside = WeekNumber("Gasto fora de casa", 12_000, 25_000, "BRL")
        assertEquals(1, (shown(training) as Scene.Week).numbers.size)
        assertEquals(2, (shown(training, nights) as Scene.Week).numbers.size)
        val three = shown(training, nights, outside) as Scene.Week
        assertEquals("2 de 3", three.numbers[0].value)
        assertEquals(PtWords.offering_uncounted, three.numbers[1].value)
        assertEquals(0f, three.numbers[1].part)
        assertTrue(three.numbers[2].value.contains("250"))
        assertEquals("Faltam 4 dias", three.line)
        assertEquals(Tap.Open("#/nova/nina/semana"), (shown() as Scene.Note).tap)
        val hidden =
            scene<Scene.Week>(Glance.Week, input(choice = Choice(SERVER, PERSON), fetched = read(week = listOf(outside))))
        assertEquals("—", hidden.numbers.single().value)
    }

    @Test
    fun theWeekOfBeforeIsNotShownAsThisOne() {
        val before = read(at = NOW - 7 * DAY_MS, week = listOf(WeekNumber("Treinos", 3, 3)))
        scene<Scene.Note>(Glance.Week, input(choice = WITH_MONEY, fetched = before))
    }

    @Test
    fun theMorningIsWhatItsRoutineWroteToday() {
        val heard = listOf(Piece("m1", "Bom dia", "nina"))
        val morning =
            scene<Scene.Said>(
                Glance.Morning,
                input(
                    told("Nina: 3 compromissos e 1 conta."),
                    fetched = read(routines = listOf(routine()), heard = heard),
                ),
            )
        assertEquals("Bom dia", morning.title)
        assertEquals("3 compromissos e 1 conta.", morning.line)
        assertEquals(listOf(Tap.Hear("m1"), Tap.Open("#/")), morning.keys.map { it.tap })
        // What the person answered since is not the summary.
        val answered = scene<Scene.Said>(Glance.Morning, input(told("Obrigado"), fetched = read(routines = listOf(routine()))))
        assertEquals("Bom dia", answered.line)
        assertEquals(listOf(Tap.Open("#/")), answered.keys.map { it.tap })
    }

    @Test
    fun theSummaryOfYesterdayIsNotShownAsOfToday() {
        for (ran in listOf(NOW - DAY_MS, null)) {
            val note = scene<Scene.Note>(Glance.Morning, input(fetched = read(routines = listOf(routine(ran = ran)))))
            assertEquals(PtWords.app_noSummaryToday, note.title)
        }
        // Just past midnight, what ran a moment ago was yesterday.
        val midnight = LocalDateTime.parse("2026-12-23T00:00").toInstant(ZoneOffset.UTC).toEpochMilli()
        val late = routine(at = "00:00", ran = midnight - 1)
        val input =
            Input(PtWords, team("nina"), null, SERVER, read(routines = listOf(late)), emptyList(), midnight, ZoneOffset.UTC)
        assertEquals(PtWords.app_noSummaryToday, (sceneOf(Glance.Morning, input) as Scene.Note).title)
    }

    @Test
    fun withNoRoutineOfTheMorningOrItsBotGoneOneIsOffered() {
        val evening = routine(at = "18:00")
        val removed = routine(agent = "gone")
        for (routines in listOf(emptyList(), listOf(evening), listOf(removed))) {
            val note = scene<Scene.Note>(Glance.Morning, input(fetched = read(routines = routines)))
            assertEquals(Tap.Open("#/rotinas"), note.tap)
        }
    }

    @Test
    fun aWidgetWhoseBotWasRemovedAsksToChooseAgain() {
        for (widget in listOf(Glance.Ask, Glance.Bot, Glance.Day)) {
            assertEquals(Tap.Choose, scene<Scene.Note>(widget, input(choice = Choice(SERVER, PERSON, "gone"))).tap)
        }
    }

    @Test
    fun aBotOpensTheTalkThatMovedLast() {
        val talks =
            listOf(
                ConversationSummary("new", agentIds = listOf("nina"), latest = "Até já", updatedAt = NOW),
                ConversationSummary("old", agentIds = listOf("nina"), latest = "Zero novidades", updatedAt = NOW - DAY_MS),
            )
        val team = team("nina").let { it.copy(workspace = it.workspace?.copy(conversations = talks)) }
        assertEquals(Tap.Open("#/conversa/new"), scene<Scene.One>(Glance.Bot, input(team)).open)
    }

    @Test
    fun talkingFromAWidgetOpensListening() {
        val ask = scene<Scene.Ask>(Glance.Ask, input())
        assertEquals(Tap.Open("#/nova/nina/falar"), ask.talk)
        assertEquals(Tap.Open("#/nova/nina"), ask.open)
        assertEquals(4, ask.shortcuts.size)
        // The call is no address: only the button of the widget makes it.
        assertEquals(Tap.Call("nina"), ask.shortcuts.last().tap)
    }
}
