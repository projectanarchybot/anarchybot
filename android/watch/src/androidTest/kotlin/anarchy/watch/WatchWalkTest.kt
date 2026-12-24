// The walk of the watch on a round emulator with no phone paired to it, against the real server with
// the imitated engine and voice. `code` comes in to it. Screens are kept as they are seen, to be
// looked at beside the drawings.
package anarchy.watch

import anarchy.shared.contract.Command
import anarchy.shared.contract.Commands
import anarchy.shared.contract.Ringing
import anarchy.shared.contract.Wire
import anarchy.shared.link.Address
import anarchy.shared.link.Entry
import anarchy.shared.link.Paired
import anarchy.shared.link.Rung
import anarchy.shared.link.Told
import anarchy.shared.link.addressOf
import anarchy.shared.state.newId
import anarchy.testing.OtherDevice
import anarchy.testing.Walk
import anarchy.testing.argument
import anarchy.testing.keep
import anarchy.testing.shell
import anarchy.testing.tellServer
import anarchy.watch.data.today
import anarchy.watch.glance.DayTile
import anarchy.watch.notify.FromPhone
import anarchy.watch.notify.TakeActivity
import android.Manifest
import android.app.Activity
import android.app.Instrumentation
import android.app.Notification
import android.app.NotificationManager
import android.app.RemoteInput
import android.content.ComponentName
import android.content.Intent
import android.content.IntentFilter
import android.os.Bundle
import android.os.SystemClock
import android.view.KeyEvent
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.performScrollTo
import androidx.core.app.NotificationCompat
import androidx.lifecycle.Lifecycle
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.rule.GrantPermissionRule
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.add
import kotlinx.serialization.json.addJsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import kotlinx.serialization.json.putJsonObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.format.DateTimeFormatter
import java.time.temporal.ChronoUnit
import java.util.Locale

/** What the fake voice hears in any recording. */
private const val HEARD = "Lembra de pagar a conta de luz sexta."

/** Long enough for the microphone to have something. */
private const val SOUND_MS = 1_500L
private const val TILE_MS = 4_000L

/** A thing of the agenda is due at a whole minute, and then the bot calls. */
private const val RINGS_MS = 150_000L

/** What the imitated engine does in a meeting, told as the name of the topic. */
private const val NOTES_A_TASK = """tool meeting_note {"kind":"task","text":"Fechar o contrato"}"""
private const val ASKS_THE_PERSON =
    """tool meeting_note {"kind":"open","text":"Qual fornecedor?","options":["O mais barato","O mais rápido"]}"""
private val DUE = DateTimeFormatter.ofPattern("yyyy-MM-dd'T'HH:mm")

/** For what was on its way to end, and then longer than the link takes between two signs of life. */
private const val SETTLE_MS = 5_000L
private const val QUIET_MS = 40_000L

@RunWith(AndroidJUnit4::class)
class WatchWalkTest : Walk() {
    @get:Rule
    val microphone: GrantPermissionRule = GrantPermissionRule.grant(Manifest.permission.RECORD_AUDIO)

    private val graph = context.graph
    private val words get() = graph.words()
    private val notices = context.getSystemService(NotificationManager::class.java)
    private val nina = newId()
    private val bento = newId()
    private lateinit var screen: ActivityScenario<MainActivity>
    private lateinit var talk: String

    @Test
    fun aWalkThroughTheWatch() {
        portuguese()
        wall.open()
        ActivityScenario.launch(MainActivity::class.java).use {
            screen = it
            comingIn()
            makingBots()
            speaking()
            withoutNetwork()
            answeringARequest()
            tooMuchForTheWrist()
            theDay()
            things()
            theRest()
            noting()
            working()
            mission()
            draft()
            calling()
            ringing()
            recording()
            largeLetters()
            noticesOfThePhone()
            pausing()
            notLookedAt()
            theCard()
        }
    }

    /** The language of the drawings, which the watch takes from the system. */
    private fun portuguese() = Locale.setDefault(Locale.forLanguageTag("pt-BR"))

    private fun workspace() =
        graph.session
            ?.state
            ?.value
            ?.workspace

    private fun tell(vararg commands: Command) = tellServer(requireNotNull(graph.session).server, *commands)

    private fun open(page: Page) = screen.onActivity { it.pages.go(page) }

    /** A key goes to who has the screen, which just after the watch starts may be the system. */
    private fun back() {
        waitOnScreen("the screen was not given back to the app") {
            var ours = false
            screen.onActivity { ours = it.hasWindowFocus() }
            ours
        }
        instrumentation.sendKeyDownUpSync(KeyEvent.KEYCODE_BACK)
    }

    /** Brought into the circle first, since the screen scrolls. */
    private fun press(matcher: SemanticsMatcher) {
        node(matcher).performScrollTo()
        tap(matcher)
    }

    /** Everything on it says what it is, and a picture of it is kept. */
    private fun seen(name: String) {
        everythingIsNamed()
        keepScreen(name)
    }

    private fun comingIn() {
        await(hasText(words.app_watch_enterByPhone))
        seen("entrar")
        press(hasText(words.app_watch_enterByPhone))
        // No phone is paired with this emulator.
        await(hasText(words.app_watch_noPhone))
        press(hasText(words.app_watch_enterByCode))
        await(hasText(words.app_address))
        compose.onNode(hasText(words.enter_button)).assertIsNotEnabled()
        seen("entrar-codigo")
        // The keyboard is the one of the system, which a walk cannot write in.
        val address = addressOf("http://127.0.0.1:$port") as Address.Good
        val entry = graph.door().enter(address, argument("code")) as Entry.In
        instrumentation.runOnMainSync { graph.enter(entry.server) }
        await(hasText(words.app_noBots))
        seen("inicio-sem-bots")
    }

    private fun makingBots() {
        tell(
            Commands.addBot(nina, "Nina", "Ajuda no dia a dia", "arch", "orange"),
            Commands.addBot(bento, "Bento", "Cuida da casa", "leaf", "green"),
        )
        await(hasText("Nina"))
        seen("inicio")
    }

    private fun speaking() {
        press(hasText("Nina"))
        await(hasText(words.app_voiceOff))
        seen("falar-sem-voz")
        back()
        tell(Command("voiceInstall", buildJsonObject { put("english", false) }))
        waitOnScreen("the voice was not turned on") { workspace()?.voice == "on" }
        press(hasText("Nina"))
        await(hasText(words.app_watch_tapToSend))
        seen("ouvindo")
        SystemClock.sleep(SOUND_MS)
        tap(hasText(words.app_watch_tapToSend))
        await(hasText("ok"))
        seen("resposta")
        talk = requireNotNull(workspace()?.conversations?.find { it.agentIds == listOf(nina) }).id
        press(hasContentDescription(words.voice_listen))
    }

    /** How many times what was spoken is in the conversation. */
    private fun said() =
        graph.session
            ?.state
            ?.value
            ?.conversations
            ?.get(talk)
            ?.messages
            ?.count { it.agentId == null && it.text == HEARD } ?: 0

    private fun withoutNetwork() {
        val before = said()
        open(Page.Talk(agentId = nina))
        await(hasText(words.app_watch_tapToSend))
        wall.shut()
        SystemClock.sleep(SOUND_MS)
        tap(hasText(words.app_watch_tapToSend))
        await(hasText(words.voice_failedToHear))
        seen("sem-rede")
        wall.open()
        press(hasText(words.pill_retry))
        waitOnScreen("what was spoken did not arrive") { said() > before }
        await(hasText("ok"))
        assertEquals(before + 1, said())
    }

    private fun answeringARequest() {
        open(Page.Home)
        graph.tell { send(talk, "use bash make") }
        await(hasText(words.mayISend))
        seen("inicio-pedido")
        press(hasText("Nina"))
        await(hasText(words.app_watch_may))
        seen("pedido")
        press(hasText(words.app_watch_may))
        waitOnScreen("the request was not answered") { workspace()?.requests?.isEmpty() == true }
    }

    private fun tooMuchForTheWrist() {
        open(Page.Answer(talk))
        graph.tell { send(talk, "echo " + "muito ".repeat(120)) }
        await(hasText(words.app_watch_isLong))
        seen("no-celular-texto")
        press(hasText(words.app_watch_openOnPhone))
        await(hasText(words.app_watch_noPhone))
        open(Page.Home)
        graph.tell { send(talk, "use bash " + "make ".repeat(40)) }
        await(hasText(words.mayISend))
        press(hasText("Nina"))
        await(hasText(words.app_watch_needsPhone))
        seen("pedido-no-celular")
        val asked = requireNotNull(workspace()?.requests?.firstOrNull()).approval.id
        graph.tell { answer(asked, "refuse") {} }
        waitOnScreen("the long request was not refused") { workspace()?.requests?.isEmpty() == true }
    }

    private fun thing(
        kind: String,
        title: String,
        date: String? = null,
        data: JsonObjectBuilder.() -> Unit = {},
    ) = Commands.saveItem(
        buildJsonObject {
            put("kind", kind)
            put("title", title)
            date?.let { put("date", it) }
            putJsonObject("data", data)
        },
    )

    private fun theDay() {
        val day = today()
        val card =
            buildJsonObject {
                put("kind", "task")
                put("title", "Revisar o orçamento")
                put("stage", "todo")
                put("agent", "Nina")
            }
        tell(
            thing("appointment", "Dentista", "${day}T23:55") { put("where", "Rua das Flores") },
            thing("medicine", "Vitamina D") {
                putJsonArray("times") { add("00:05") }
                put("dose", "1 comprimido")
            },
            thing("bill", "Conta de luz", day) {
                putJsonObject("amount") {
                    put("cents", 18_990)
                    put("currency", "BRL")
                }
            },
            thing("parcel", "Fone novo", day) { put("last_state", "Saiu para entrega") },
            thing("habit", "Caminhar") { put("per_week", 3) },
            thing("reminder", "Ligar para a Ana", "${day}T00:01"),
            thing("task", "Comprar presente", day),
            thing("entry", "Leite"),
            thing("meal", "Frango assado", day) { putJsonArray("ingredients") { add("Batata") } },
            Commands.saveItem(card),
        )
        graph.tell { graph.day.ask(this) }
        waitOnScreen("the things of the day were not read") { graph.day.items.size == 10 }
        open(Page.Home)
        press(hasText(words.app_watch_label_day))
        await(hasText("Dentista"))
        seen("hoje")
        medicine()
        press(hasText("Conta de luz"))
        seen("conta")
        press(hasText(words.app_watch_paid))
        awaitGone(hasText(words.app_watch_paid))
        press(hasText("Caminhar"))
        seen("habito")
        press(hasText(words.app_watch_oneMore))
        await(hasText(words.app_watch_ofCount(1, 3)))
        back()
        press(hasText("Ligar para a Ana"))
        await(hasText(words.app_watch_didIt))
        seen("lembrete")
        back()
        press(hasText(words.app_watch_forToday))
        press(hasText("Comprar presente"))
        await(hasContentDescription(words.app_watch_done))
        seen("tarefas")
        back()
        press(hasText(words.app_watch_shopping))
        await(hasText("Leite"))
        seen("compras")
        back()
        dinner()
        press(hasText(words.app_heardSummary))
        await(hasText(words.app_watch_goodMorning))
        seen("resumo")
    }

    /** One thing of each kind that had no picture. */
    private fun things() {
        val day = today()
        val soon = LocalDateTime.now().plusMinutes(30).format(DUE)
        tell(
            thing("upkeep", "Troca de óleo", LocalDate.now().minusDays(1).toString()),
            thing("contact", "Marina", day),
            thing("appointment", "Consulta", soon),
        )
        graph.tell { graph.day.ask(this) }
        // The thing, what its screen says of it and the name of the picture.
        val pictures =
            listOf(
                Triple("Fone novo", "Saiu para entrega", "encomenda"),
                Triple("Troca de óleo", "Troca de óleo", "carro-e-casa"),
                Triple("Marina", "Marina", "aniversario"),
                Triple("Consulta", "Consulta", "compromisso"),
            )
        for ((title, shown, picture) in pictures) {
            waitOnScreen("$title was not read") { graph.day.items.any { it.title == title } }
            open(Page.Thing(graph.day.items.first { it.title == title }.id))
            await(hasText(shown, substring = true))
            seen(picture)
        }
        open(Page.Home)
    }

    private fun medicine() {
        press(hasText("Vitamina D"))
        await(hasText(words.app_watch_taken))
        seen("remedio")
        press(hasText(words.app_watch_taken))
        await(hasText("Dentista"))
    }

    private fun kept(
        kind: String,
        title: String,
    ) = graph.day.items.count { it.kind == kind && it.title == title }

    private fun dinner() {
        press(hasText("Frango assado"))
        await(hasText(words.app_missing("batata")))
        seen("cardapio")
        press(hasText(words.app_addToList))
        waitOnScreen("what was missing is not on the list") { kept("entry", "Batata") == 1 }
    }

    /** Said, shown before it is kept, and kept once. */
    private fun noting() {
        open(Page.More)
        press(hasText(words.things_note))
        say()
        seen("anotar")
        press(hasText(words.app_watch_right))
        waitOnScreen("what was said was not kept") { kept("reminder", "Pagar a conta de luz") == 1 }
        expense()
    }

    /** Written by the keyboard of the system, since the fake voice hears only one thing. */
    private fun expense() {
        val typed = Intent()
        RemoteInput.addResultsToIntent(
            arrayOf(RemoteInput.Builder("typed").build()),
            typed,
            Bundle().apply { putCharSequence("typed", "gastei R$ 32,50 na padaria") },
        )
        val keyboard =
            instrumentation.addMonitor(
                IntentFilter("android.support.wearable.input.action.REMOTE_INPUT"),
                Instrumentation.ActivityResult(Activity.RESULT_OK, typed),
                true,
            )
        open(Page.Note)
        say()
        press(hasText(words.app_watch_change))
        await(hasText("Padaria", substring = true))
        seen("gasto")
        press(hasText(words.app_watch_right))
        instrumentation.removeMonitor(keyboard)
    }

    private fun working() {
        fun busy() = workspace()?.live?.any { it.conversationId == talk && it.activity.state == "working" } == true
        graph.tell { send(talk, "wait") }
        waitOnScreen("the bot did not begin") { busy() }
        open(Page.Working(talk, nina))
        await(hasText(words.app_watch_stop))
        seen("trabalhando")
        press(hasText(words.app_watch_stop))
        waitOnScreen("the bot was not stopped") { !busy() }
        open(Page.Home)
    }

    private fun mission() {
        val flow = newId()
        tell(
            Command(
                "putFlow",
                buildJsonObject {
                    put("id", flow)
                    put("name", "Festa da Marina")
                    putJsonArray("steps") {
                        addJsonObject {
                            put("agentId", nina)
                            put("task", "wait")
                            put("wait", false)
                        }
                    }
                },
            ),
        )
        tell(
            Command(
                "runFlow",
                buildJsonObject {
                    put("id", flow)
                    put("conversationId", newId())
                    putJsonObject("message") {
                        put("id", newId())
                        put("text", "vai")
                    }
                },
            ),
        )

        fun run() = workspace()?.runs?.find { it.state == "running" }
        waitOnScreen("the flow did not run") { run() != null }
        open(Page.Mission)
        await(hasText("Festa da Marina"))
        seen("missao")
        val id = requireNotNull(run()).id
        tell(Command("stopFlow", buildJsonObject { put("runId", id) }))
        waitOnScreen("the flow was not stopped") { run() == null }
        open(Page.Home)
    }

    /** The account is of the fake e-mail server, and the draft of the person. */
    private fun draft() {
        fun server(name: String) =
            buildJsonObject {
                put("host", "127.0.0.1")
                put("port", argument(name).toInt())
            }
        tell(
            Command(
                "addMailAccount",
                buildJsonObject {
                    putJsonObject("account") {
                        put("address", "ana@example.com")
                        put("password", "senha-do-app")
                        put("imap", server("imap"))
                        put("smtp", server("smtp"))
                    }
                },
            ),
        )
        val put =
            Command(
                "putMailDraft",
                buildJsonObject {
                    putJsonObject("draft") {
                        putJsonArray("to") { add("rita@example.com") }
                        put("subject", "Domingo")
                        put("text", "Oi, Rita! Vou sim, chego ao meio-dia.")
                    }
                },
            )
        val answer = OtherDevice(requireNotNull(graph.session).server).use { it.tell(put) }.single()
        val id = requireNotNull(answer["mailDraft"]).jsonObject.getValue("id").jsonPrimitive.content
        open(Page.Draft(id))
        await(hasText("chego ao meio-dia", substring = true))
        seen("rascunho")
        open(Page.Home)
    }

    /** Speaks to the screen that listens, until it shows what it understood. */
    private fun say() {
        await(hasText(words.app_watch_tapToSend))
        SystemClock.sleep(SOUND_MS)
        tap(hasText(words.app_watch_tapToSend))
        await(hasText(words.app_watch_right))
    }

    /** One of the screens of "Mais", and back to it. */
    private fun fromMore(
        row: String,
        picture: String,
        there: SemanticsMatcher,
    ) {
        press(hasText(row))
        await(there)
        awaitGone(hasText(words.app_watch_pauseAll))
        seen(picture)
        back()
        await(hasText(words.app_watch_pauseAll))
    }

    private fun theRest() {
        open(Page.Home)
        press(hasText(words.app_watch_more))
        await(hasText(words.app_watch_pauseAll))
        seen("mais")
        fromMore(words.apps.getValue("quadro"), "quadro", hasText("Revisar o orçamento"))
        fromMore(words.apps.getValue("rotinas"), "rotinas", hasText(words.apps.getValue("rotinas")))
        fromMore(words.apps.getValue("automacoes"), "automacoes", hasText(words.apps.getValue("automacoes")))
        fromMore(words.apps.getValue("email"), "email", hasText(words.apps.getValue("email")))
        fromMore(words.apps.getValue("uso"), "uso", hasText(words.apps.getValue("uso")))
        fromMore(words.app_server, "servidor", hasText(words.app_watch_allWell) or hasText(words.app_watch_openOnPhone))
        fromMore(words.app_watch_howAreYou, "como-esta", hasText(words.app_watch_well))
    }

    private fun calling() {
        val group = newId()
        tell(Commands.create(group, listOf(nina, bento), newId(), "echo oi"))
        waitOnScreen("the group did not show") { workspace()?.conversations?.any { it.id == group } == true }
        open(Page.Calls)
        await(hasText(words.app_watch_meeting))
        seen("ligar")
        press(hasText("Nina"))
        await(hasContentDescription(words.app_watch_hangUp))
        waitOnScreen("the server did not take the call") { graph.live?.since != null }
        seen("ligacao")
        aFingerFits(hasContentDescription(words.app_watch_mute))
        press(hasContentDescription(words.app_watch_mute))
        await(hasContentDescription(words.app_watch_unmute))
        press(hasContentDescription(words.app_watch_hangUp))
        awaitGone(hasContentDescription(words.app_watch_hangUp))
        press(hasText(words.app_watch_meeting))
        await(hasText(words.call_phone))
        seen("grupo")
        meeting(group)
        unplanned()
    }

    private fun held(group: String) =
        graph.session
            ?.state
            ?.value
            ?.conversations
            ?.get(group)
            ?.meetings
            ?.lastOrNull()

    private fun hangUp() {
        press(hasContentDescription(words.app_watch_hangUp))
        awaitGone(hasContentDescription(words.app_watch_hangUp))
    }

    /** "Ligar" of a group with no meeting on the way marks one and calls. */
    private fun unplanned() {
        val group = newId()
        tell(Commands.create(group, listOf(nina, bento), newId(), "echo oi"))
        waitOnScreen("the group did not show") { workspace()?.conversations?.any { it.id == group } == true }
        open(Page.Team(group))
        press(hasText(words.call_phone))
        await(hasContentDescription(words.app_watch_hangUp))
        waitOnScreen("the server did not take the call") { graph.live?.since != null }
        hangUp()
        val id = requireNotNull(held(group)) { "no meeting was marked" }.id
        tell(Command("meetingEnd", buildJsonObject { put("id", id) }))
        open(Page.Home)
    }

    /** What is drawn small is still touched as wide as a finger, which is 48 dp of the system. */
    private fun aFingerFits(matcher: SemanticsMatcher) {
        val least = 48 * context.resources.displayMetrics.density
        val touched = node(matcher).fetchSemanticsNode().touchBoundsInRoot
        assertTrue("touched in $touched, under $least px", touched.width >= least - 1 && touched.height >= least - 1)
    }

    /** The meeting of a group, where the floor is passed on by the raised hand. */
    private fun meeting(group: String) {
        tell(
            Command(
                "meetingPlan",
                buildJsonObject {
                    put("conversationId", group)
                    put("zone", "UTC")
                },
            ),
        )

        waitOnScreen("the meeting was not marked") { held(group) != null }
        val id = requireNotNull(held(group)).id
        tell(agenda(id))
        press(hasText(words.call_phone))
        await(hasText("Qual fornecedor?"))
        await(hasContentDescription(words.meetings_pass))
        seen("reuniao")
        press(hasText("Qual fornecedor?"))
        await(hasText("O mais rápido"))
        seen("decidir")
        back()
        press(hasContentDescription(words.meetings_pass))
        hangUp()
        tell(Command("meetingEnd", buildJsonObject { put("id", id) }))
        open(Page.Team(group))
        await(hasText(words.app_watch_onPhone))
        seen("ata")
        // Its meeting over, "Ligar" marks the next one.
        press(hasText(words.call_phone))
        await(hasContentDescription(words.app_watch_hangUp))
        waitOnScreen("no call after the meeting was over") { graph.live?.since != null }
        hangUp()
        tell(Command("meetingEnd", buildJsonObject { put("id", requireNotNull(held(group)).id) }))
    }

    /**
     * The imitated engine does what a topic says. The last ones nobody finishes: bots that answer at
     * once end the meeting before the hand is up.
     */
    private fun agenda(meetingId: String) =
        Command(
            "meetingSave",
            buildJsonObject {
                put("id", meetingId)
                putJsonObject("edit") {
                    putJsonArray("bots") { listOf(nina, bento).forEach { add(it) } }
                    putJsonArray("topics") {
                        listOf(
                            bento to NOTES_A_TASK,
                            nina to ASKS_THE_PERSON,
                            nina to "wait",
                            bento to "wait",
                        ).forEach { (bot, title) ->
                            addJsonObject {
                                put("title", title)
                                put("agentId", bot)
                                put("minutes", 3)
                            }
                        }
                    }
                    put("toBoard", false)
                    put("every", "once")
                    put("weekday", 1)
                    put("at", "")
                }
            },
        )

    private fun ringingNow() =
        graph.session
            ?.state
            ?.value
            ?.phone
            ?.ringing

    private fun phoneRings(id: String) =
        FromPhone.heard(
            context,
            Paired.RING,
            Wire.encodeToString(Rung.serializer(), Rung(Ringing(id, nina, talk), "Nina")).encodeToByteArray(),
        )

    /** Things the server calls about, one a minute, so that one walk waits once for them all. */
    private fun markedToRing(vararg bots: String) {
        val first = LocalDateTime.now().plusSeconds(70).truncatedTo(ChronoUnit.MINUTES)
        val commands =
            bots.mapIndexed { index, bot ->
                val at = first.plusMinutes(index.toLong()).format(DUE)
                Commands.saveItem(
                    buildJsonObject {
                        put("kind", "task")
                        put("title", "Regar as plantas ${index + 1}")
                        put("agent", bot)
                        put("date", at)
                        put("remind", at)
                        put("ring", true)
                    },
                )
            }
        tell(*commands.toTypedArray())
    }

    private fun rings(): Ringing {
        compose.waitUntil(RINGS_MS) { ringingNow() != null }
        await(hasText(words.app_watch_isCalling))
        return requireNotNull(ringingNow())
    }

    private fun ringing() {
        val take = ComponentName(context, TakeActivity::class.java)
        assertFalse("another app can take the call", context.packageManager.getActivityInfo(take, 0).exported)
        rungByThePhone()
        rungDuringACall()

        val lia = newId()
        tell(Commands.addBot(lia, "Lia", "Cuida das plantas", "leaf", "violet"))
        open(Page.Home)
        markedToRing("Nina", "Lia", "Nina")
        refusedWithoutNetwork()
        rungByARemovedBot(lia)
        takenFromTheNotice()
    }

    /** The app closed: the notice the phone asks for, which its word takes away. */
    private fun rungByThePhone() {
        screen.moveToState(Lifecycle.State.CREATED)
        phoneRings("r1")
        waitOnScreen("no notice of the ring") { noticeOf("ringing") != null }
        assertEquals(2, NotificationCompat.getActionCount(requireNotNull(noticeOf("ringing"))))
        assertTrue("ringing opened the call", graph.live == null)
        FromPhone.heard(context, Paired.RING_OVER, "r1".encodeToByteArray())
        waitOnScreen("the notice stayed after the phone answered") { noticeOf("ringing") == null }
        screen.moveToState(Lifecycle.State.RESUMED)
    }

    private fun rungDuringACall() {
        open(Page.Calls)
        press(hasText("Nina"))
        waitOnScreen("the server did not take the call") { graph.live?.since != null }
        screen.moveToState(Lifecycle.State.CREATED)
        phoneRings("r2")
        SystemClock.sleep(SETTLE_MS)
        assertTrue("it rang over a call", noticeOf("ringing") == null)
        screen.moveToState(Lifecycle.State.RESUMED)
        hangUp()
    }

    private fun refusedWithoutNetwork() {
        rings()
        seen("chamada")
        assertTrue("ringing opened the call", graph.live == null)
        aFingerFits(hasContentDescription(words.call_answer))
        wall.shut()
        await(hasText(words.call_states.getValue("onHold")))
        seen("chamada-sem-rede")
        wall.open()
        graph.tell { retryNow() }
        await(hasText(words.app_watch_isCalling))
        press(hasContentDescription(words.call_notNow))
        waitOnScreen("it still rings") { ringingNow() == null }
        assertTrue("refusing opened the call", graph.live == null)
    }

    private fun rungByARemovedBot(bot: String) {
        rings()
        tell(Command("removeAgent", buildJsonObject { put("agentId", bot) }))
        press(hasContentDescription(words.call_answer))
        await(hasText(words.call_failed))
        seen("chamada-recusada")
        waitOnScreen("it still rings") { ringingNow() == null }
        open(Page.Home)
    }

    private fun takenFromTheNotice() {
        val id = rings().id
        val taken = Intent(context, TakeActivity::class.java).putExtra(TakeActivity.RING, id)
        context.startActivity(taken.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        await(hasContentDescription(words.app_watch_hangUp))
        waitOnScreen("the server did not take the call") { graph.live?.since != null }
        hangUp()
    }

    private fun conversations() = workspace()?.conversations?.size ?: 0

    private fun recordFor() {
        press(hasText(words.app_watch_record))
        await(hasText(words.voice_recording))
        SystemClock.sleep(SOUND_MS)
    }

    private fun recording() {
        val before = conversations()
        open(Page.Record)
        recordFor()
        seen("gravando")
        press(hasText(words.app_watch_finish))
        await(hasText(words.app_watch_sentRecording))
        seen("gravada")
        waitOnScreen("the recording did not get there") { conversations() == before + 1 }
        // Without a network nothing is lost: it goes once there is one.
        recordFor()
        wall.shut()
        press(hasText(words.app_watch_finish))
        await(hasText(words.app_watch_sendsLater))
        wall.open()
        screen.moveToState(Lifecycle.State.CREATED)
        screen.moveToState(Lifecycle.State.RESUMED)
        waitOnScreen("what was recorded without a network was lost") { conversations() == before + 2 }
    }

    /** Twice the size: everything is still reached by scrolling. */
    private fun largeLetters() {
        shell("settings put system font_scale 2.0")
        portuguese()
        open(Page.Home)
        await(hasText("Nina"))
        keepScreen("inicio-letras-grandes")
        node(hasText(words.app_watch_more)).performScrollTo().assertIsDisplayed()
        open(Page.Today)
        keepScreen("hoje-letras-grandes")
        node(hasText(words.app_watch_talk)).performScrollTo().assertIsDisplayed()
        open(Page.Note)
        say()
        node(hasText(words.app_watch_right)).performScrollTo().assertIsDisplayed()
        keepScreen("anotar-letras-grandes")
        open(Page.Home)
        shell("settings put system font_scale 1.0")
        portuguese()
    }

    private fun noticeOf(tag: String): Notification? = notices.activeNotifications.find { it.tag == tag }?.notification

    private fun phoneTells(told: Told) =
        FromPhone.heard(context, Paired.NOTICE, Wire.encodeToString(Told.serializer(), told).encodeToByteArray())

    private fun noticesOfThePhone() {
        open(Page.Home)
        graph.tell { send(talk, "use bash make") }
        waitOnScreen("nothing was asked") { workspace()?.requests?.isNotEmpty() == true }
        val approval = requireNotNull(workspace()?.requests?.firstOrNull()).approval.id
        val told = Told(talk, "Nina", "make", "#/conversa/$talk", approval)
        // Told twice, as after a reconnection: one notice.
        repeat(2) { phoneTells(told) }
        waitOnScreen("no notice of the request") { noticeOf(talk) != null }
        assertEquals(1, notices.activeNotifications.count { it.tag == talk })
        val may = NotificationCompat.getAction(requireNotNull(noticeOf(talk)), 1)
        requireNotNull(may?.actionIntent).send()
        waitOnScreen("not answered from the notice") { workspace()?.requests?.isEmpty() == true }
        waitOnScreen("the answered notice stayed") { noticeOf(talk) == null }
        // Taken off on the phone, it leaves the watch.
        phoneTells(Told("conta", "Nina", "A conta de luz vence hoje"))
        waitOnScreen("no notice of the reminder") { noticeOf("conta") != null }
        FromPhone.heard(context, Paired.GONE, "conta".encodeToByteArray())
        waitOnScreen("the notice taken off on the phone stayed") { noticeOf("conta") == null }
    }

    private fun pausing() {
        open(Page.More)
        press(hasText(words.app_watch_pauseAll))
        await(hasText(words.app_watch_pauseAsk))
        seen("pausar")
        press(hasText(words.app_watch_pause))
        await(hasText(words.app_watch_paused))
    }

    /** With no screen of it seen, the watch says nothing to the server: the battery is left alone. */
    private fun notLookedAt() {
        screen.moveToState(Lifecycle.State.CREATED)
        SystemClock.sleep(SETTLE_MS)
        val before = wall.passed.get()
        SystemClock.sleep(QUIET_MS)
        assertEquals("something went to or came from the server", before, wall.passed.get())
    }

    /** The card of the day, put on the face as the system lets a developer do. Only its picture is kept. */
    private fun theCard() {
        val card = "${context.packageName}/${DayTile::class.java.name}"
        shell("am broadcast -a com.google.android.wearable.app.DEBUG_SURFACE --es operation add-tile --ecn component $card")
        shell("am broadcast -a com.google.android.wearable.app.DEBUG_SYSUI --es operation show-tile --ei index 0")
        SystemClock.sleep(TILE_MS)
        keep("cartao", instrumentation.uiAutomation.takeScreenshot())
    }
}
