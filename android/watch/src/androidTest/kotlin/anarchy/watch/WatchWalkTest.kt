// The walk of the watch on a round emulator with no phone paired to it, against the real server with
// the imitated engine and voice. `code` comes in to it. Screens are kept as they are seen, to be
// looked at beside the drawings.
package anarchy.watch

import anarchy.shared.contract.Command
import anarchy.shared.contract.Commands
import anarchy.shared.contract.Wire
import anarchy.shared.link.Address
import anarchy.shared.link.Entry
import anarchy.shared.link.Paired
import anarchy.shared.link.Told
import anarchy.shared.link.addressOf
import anarchy.shared.state.newId
import anarchy.testing.Walk
import anarchy.testing.argument
import anarchy.testing.keep
import anarchy.testing.shell
import anarchy.testing.tellServer
import anarchy.watch.data.today
import anarchy.watch.glance.DayTile
import anarchy.watch.notify.FromPhone
import android.Manifest
import android.app.Notification
import android.app.NotificationManager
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
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import kotlinx.serialization.json.putJsonObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import java.util.Locale

/** What the fake voice hears in any recording. */
private const val HEARD = "Lembra de pagar a conta de luz sexta."

/** Long enough for the microphone to have something. */
private const val SOUND_MS = 1_500L
private const val TILE_MS = 4_000L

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
            theRest()
            noting()
            calling()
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

        fun held() =
            graph.session
                ?.state
                ?.value
                ?.conversations
                ?.get(group)
                ?.meetings
                ?.lastOrNull()
        waitOnScreen("the meeting was not marked") { held() != null }
        tell(agenda(requireNotNull(held()).id))
        press(hasText(words.call_phone))
        await(hasContentDescription(words.meetings_pass))
        seen("reuniao")
        press(hasContentDescription(words.meetings_pass))
        press(hasContentDescription(words.app_watch_hangUp))
        awaitGone(hasContentDescription(words.app_watch_hangUp))
        tell(Command("meetingEnd", buildJsonObject { put("id", requireNotNull(held()).id) }))
    }

    /** Topics nobody finishes, or bots that answer at once end the meeting before the hand is up. */
    private fun agenda(meetingId: String) =
        Command(
            "meetingSave",
            buildJsonObject {
                put("id", meetingId)
                putJsonObject("edit") {
                    putJsonArray("bots") { listOf(nina, bento).forEach { add(it) } }
                    putJsonArray("topics") {
                        listOf(nina, bento).forEach { bot ->
                            addJsonObject {
                                put("title", "wait")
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
