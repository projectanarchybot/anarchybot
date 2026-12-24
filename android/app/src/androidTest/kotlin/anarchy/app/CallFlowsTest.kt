// The calls and the meetings on an emulator, against the real server with the imitated engine and
// voice: one walk, in the order in which the voice is off and then on.
package anarchy.app

import anarchy.app.call.DialActivity
import anarchy.shared.contract.Command
import anarchy.shared.link.LinkState
import anarchy.shared.link.Server
import anarchy.testing.shell
import anarchy.testing.until
import android.Manifest
import android.app.NotificationManager
import android.content.ComponentName
import android.os.SystemClock
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextInput
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.rule.GrantPermissionRule
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonObject
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.RequestBody.Companion.toRequestBody
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import java.time.LocalDateTime
import java.time.format.DateTimeFormatter
import java.time.temporal.ChronoUnit
import kotlin.math.abs

/** Longer than a line may stay fallen. */
private const val FALLEN_MS = 150_000L

/** A thing of the agenda is due at a whole minute, and then the bot calls. */
private const val RINGS_MS = 150_000L
private const val MEETING_MS = 90_000L

@RunWith(AndroidJUnit4::class)
class CallFlowsTest : Walking() {
    @get:Rule
    val permissions: GrantPermissionRule =
        GrantPermissionRule.grant(
            Manifest.permission.POST_NOTIFICATIONS,
            Manifest.permission.RECORD_AUDIO,
            Manifest.permission.CAMERA,
        )

    private lateinit var alone: String
    private lateinit var group: String

    @Test
    fun callsAndMeetings() {
        graph.guarded = false
        graph.choices.language("pt")
        graph.ears = Voice::ear
        wall.open()
        ActivityScenario.launch(MainActivity::class.java).use {
            await(hasText(words.enter_title))
            typeTheWayIn()
            await(hasText(words.noBot_title))
            val nina = makeBot("Nina", "Ajuda no dia a dia", "arch", "orange")
            val bia = makeBot("Bia", "Cuida das contas", "leaf", "violet")
            group = talk(listOf(nina, bia), "echo bom dia")
            meetingInWriting()
            voiceOn()
            alone = talk(listOf(nina), "echo oi")
            aCall()
            writingAndAnswering()
            leavingItsScreen()
            showingTheCamera()
            fromTheWidget(nina, bia)
            fromTheComputerAndBack()
            theNetworkFalls()
            aBotCalls()
            meetingByVoice()
            onlyLooking()
        }
    }

    /** A new conversation with these bots, on the screen. */
    private fun talk(
        bots: List<String>,
        first: String,
    ) = begin(bots, first).also(::open)

    private fun open(conversationId: String) {
        comeBack("#/conversa/$conversationId")
        await(tag("ask"))
    }

    /** By the button of the conversation on the screen. */
    private fun callFromHere() {
        tap(hasContentDescription(words.call_phone))
        listening()
        await(tag("callBody"))
    }

    private fun hangUp() {
        tap(hasContentDescription(words.call_hangUp))
        microphoneClosed()
    }

    private fun planned(vararg topics: String) {
        tap(hasContentDescription(words.meetings_start))
        await(tag("topic"))
        for (topic in topics) {
            node(tag("addTopic")).performScrollTo().performClick()
            node(tag("topicName")).performTextInput(topic)
            node(hasText(words.meetings_whose, substring = true)).performScrollTo()
            tap(hasText(words.meetings_whose, substring = true))
            tap(hasText("Nina"))
            node(tag("saveTopic")).performScrollTo()
            tap(tag("saveTopic"))
        }
    }

    private fun meetingInWriting() {
        // The imitated engine does what the topic says, as a bot would note what was agreed.
        planned("""tool meeting_note {"kind":"task","text":"Pedir café"}""")
        await(hasText("Pedir café", substring = true))
        picture("reuniao-marcar")
        everythingIsNamed()
        tap(tag("begin"))
        until("the meeting did not end", MEETING_MS) { meetings().any { it.state == "ended" } }
        await(tag("record"))
        picture("reuniao-registro")
        node(hasText(words.meetings_put(1))).performScrollTo()
        tap(hasText(words.meetings_put(1)))
        until("the task was not put on the board") { meetings().any { meeting -> meeting.points.any { it.confirmed } } }
    }

    private fun meetings() =
        state
            ?.conversations
            ?.get(group)
            ?.meetings
            .orEmpty()

    /** The topics of the meeting going on, and which one it is in. */
    private fun agenda() = goingTopics().map { it.title }

    private fun onTopic() = goingTopics().indexOfFirst { it.state == "now" }

    private fun goingTopics() = meetings().find { it.state == "going" }?.topics.orEmpty()

    private fun aCall() {
        callFromHere()
        picture("call-listening")
        everythingIsNamed()
        Voice.say()
        until("the bot did not speak") { (graph.call?.spoken ?: 0f) > 0f }
        picture("call-speaking")
        listening()
        tap(hasContentDescription(words.call_mic))
        until("not muted") { view?.talk?.muted == true }
        Voice.say()
        await(hasText(words.call_noSound))
        picture("call-muted")
        tap(hasText(words.call_unmute))
        until("still muted") { view?.talk?.muted == false }
    }

    private fun writingAndAnswering() {
        tap(hasContentDescription(words.call_write))
        say("use bash make")
        await(tag("allow"))
        picture("call-asking")
        tap(tag("allow"))
        awaitGone(tag("allow"))
        listening()
        tap(hasContentDescription(words.call_write))
        shell("settings put system font_scale 2.0")
        compose.waitForIdle()
        node(hasContentDescription(words.call_hangUp)).assertIsDisplayed()
        // What was said gives way to the card of the request, and is never under it.
        waitOnScreen("the words of the call are cut") {
            val said = node(tag("subtitles")).fetchSemanticsNode()
            abs(said.size.height - said.boundsInRoot.height) <= 1f
        }
        picture("call-letras-grandes")
        shell("settings put system font_scale 1.0")
        device.setOrientationLeft()
        await(tag("callBody"))
        node(hasContentDescription(words.call_hangUp)).assertIsDisplayed()
        device.setOrientationNatural()
        await(tag("callBody"))
    }

    private fun leavingItsScreen() {
        device.pressBack()
        await(tag("callBar"))
        picture("call-minimized")
        tap(hasContentDescription(words.call_back))
        await(tag("callBody"))
        hangUp()
        await(tag("callCard"))
        picture("call-kept")
    }

    private fun showingTheCamera() {
        callFromHere()
        tap(hasContentDescription(words.call_camera))
        await(hasText(words.call_showingCamera))
        assertTrue("the camera is not on", view?.showing == true)
        picture("call-showing")
        tap(hasText(words.call_stopShowing))
        until("still showing") { view?.showing == false }
        hangUp()
    }

    /** "Ligar" of the widget "Pedir". An address from outside only opens a screen. */
    private fun fromTheWidget(
        spokenTo: String,
        never: String,
    ) {
        comeBack("#/ligacao/$alone")
        // Nothing here can wait for a screen that was not asked for.
        SystemClock.sleep(1_000)
        compose.waitForIdle()
        assertTrue("an address started a call", graph.call == null)
        microphoneClosed()
        val way = ComponentName(context, DialActivity::class.java)
        assertFalse("another app can make the app call", context.packageManager.getActivityInfo(way, 0).exported)
        context.startActivity(DialActivity.intent(context, spokenTo))
        listening()
        await(tag("callBody"))
        assertEquals(spokenTo, graph.call?.agentId)
        hangUp()
        // A bot never spoken to alone has no conversation to call in: it is opened.
        context.startActivity(DialActivity.intent(context, never))
        await(hasText("Bia", substring = true))
        assertTrue(graph.call == null)
        microphoneClosed()
        open(alone)
    }

    private fun ongoing() = state?.phone?.ongoing

    /** The messages of the conversation with one bot that hold what the voice of the test says. */
    private fun heardOfMe() =
        state
            ?.conversations
            ?.get(alone)
            ?.messages
            .orEmpty()
            .count { "Lembra de pagar" in it.text }

    private fun fromTheComputerAndBack() {
        callFromHere()
        val before = heardOfMe()
        Voice.say()
        until("what was said is not in the conversation") { heardOfMe() > before }
        val said = heardOfMe()
        until("the server does not say the call is on") { ongoing() != null }
        val id = requireNotNull(ongoing()).id
        elsewhere {
            tell(
                Command(
                    "callTake",
                    buildJsonObject {
                        put("callId", id)
                        put("language", "pt")
                    },
                ),
            )
            microphoneClosed()
            await(tag("elsewhere"))
            picture("call-elsewhere")
            tap(hasText(words.call_bringHere))
            await(tag("callBody"))
            listening()
            // Ended from there, it ends here.
            tell(Command("callHangUp", buildJsonObject { put("callId", id) }))
        }
        microphoneClosed()
        await(tag("ask"))
        assertTrue("what was said was lost on the way", heardOfMe() >= said)
    }

    private fun theNetworkFalls() {
        callFromHere()
        wall.shut()
        await(hasText(words.call_states["onHold"]!!))
        picture("call-sem-rede")
        wall.open()
        listening()
        wall.shut()
        until("a call without a line did not end", FALLEN_MS) { graph.call == null }
        microphoneClosed()
        wall.open()
        until("the line did not come back", FALLEN_MS) { state?.link == LinkState.Online }
    }

    /** A reminder that the person marked for the bot to call about. */
    private fun markedToRing(title: String) {
        val at =
            LocalDateTime
                .now()
                .plusSeconds(70)
                .truncatedTo(ChronoUnit.MINUTES)
                .format(DateTimeFormatter.ofPattern("yyyy-MM-dd'T'HH:mm"))
        val item =
            buildJsonObject {
                putJsonObject("item") {
                    put("kind", "reminder")
                    put("title", title)
                    put("date", at)
                    put("remind", at)
                    put("ring", true)
                }
            }
        var answered = false
        var refused = ""
        graph.tell {
            ask(Command("saveItem", item)) {
                if (it.error != null) refused = it.reason
                answered = true
            }
        }
        until("the reminder was not taken") { answered }
        assertEquals("", refused)
    }

    private fun ringing() = state?.phone?.ringing

    private fun aBotCalls() {
        markedToRing("Ligar para a Ana")
        until("the bot did not call", RINGS_MS) { ringing() != null }
        await(tag("ringing"))
        picture("call-ringing")
        everythingIsNamed()
        tap(hasContentDescription(words.call_notNow))
        until("it still rings") { ringing() == null }
        microphoneClosed()

        // With the app out of sight, it rings by a notice.
        keepOpen(true)
        leaveTheScreen()
        markedToRing("Regar as plantas")
        val notices = context.getSystemService(NotificationManager::class.java)
        until("no notice of the call", RINGS_MS) { notices.activeNotifications.any { it.tag == "ringing" } }
        assertFalse("ringing opened the microphone", Voice.held(context))
        comeBack()
        tap(hasContentDescription(words.call_answer))
        keepOpen(false)
        listening()
        until("the notice of the ring stayed") { notices.activeNotifications.none { it.tag == "ringing" } }
        await(tag("callBody"))
        hangUp()
    }

    private fun meetingByVoice() {
        open(group)
        // The bot stays in each of these turns until it is taken from it: the meeting waits there.
        planned("wait", "wait")
        tap(tag("begin"))
        await(tag("callBody"))
        await(tag("round"))
        until("the meeting did not reach the turn that waits", MEETING_MS) { onTopic() == agenda().indexOf("wait") }
        picture("reuniao-voz")
        everythingIsNamed()
        tap(hasContentDescription(words.meetings_seeAgenda))
        await(tag("meetingSide"))
        picture("reuniao-voz-pauta")
        tap(hasContentDescription(words.meetings_seeAgenda))
        tap(hasContentDescription(words.meetings_pass))
        until("the turn was not passed", MEETING_MS) { onTopic() == agenda().lastIndexOf("wait") }
        tap(hasContentDescription(words.meetings_finish))
        until("the meeting did not end its call", MEETING_MS) { graph.call == null }
        microphoneClosed()
        until("no record of the meeting", MEETING_MS) { meetings().count { it.state == "ended" } == 2 }
    }

    /** Who was invited only to look is offered no call and no meeting. */
    private fun onlyLooking() {
        var link: String? = null
        graph.tell {
            ask(
                Command(
                    "invite",
                    buildJsonObject {
                        put("label", "Visita")
                        put("role", "viewer")
                    },
                ),
            ) { link = (it.body["link"] as? JsonPrimitive)?.content }
        }
        until("no invitation was made") { link != null }
        val origin = requireNotNull(graph.session).server.origin
        val door = graph.door()
        val joining =
            buildJsonObject {
                put("invite", requireNotNull(link).substringAfter("#invite="))
                put("name", "Rui")
            }.toString().toRequestBody("application/json".toMediaType())
        val cookie =
            door.client.newCall(door.request(origin, "/session").post(joining).build()).execute().use {
                requireNotNull(it.header("Set-Cookie")) { "the invitation was not taken: ${it.code}" }.substringBefore(';')
            }
        instrumentation.runOnMainSync {
            graph.leave()
            graph.enter(Server(origin, cookie))
        }
        until("not in as one who only looks", MEETING_MS) { state?.watches == true }
        for (conversation in listOf(alone, group)) {
            comeBack("#/conversa/$conversation")
            // The screen changes when the system delivers it, which nothing here can wait for.
            SystemClock.sleep(1_000)
            compose.waitForIdle()
            for (offered in listOf(words.call_phone, words.meetings_start, words.meetings_join)) {
                assertTrue(compose.onAllNodes(hasContentDescription(offered)).fetchSemanticsNodes().isEmpty())
            }
        }
        microphoneClosed()
    }
}
