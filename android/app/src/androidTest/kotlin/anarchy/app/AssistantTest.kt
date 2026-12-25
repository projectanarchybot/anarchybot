// The app as the assistant of the phone, and the alarms a bot sets on it, on an emulator against
// the real server with the imitated engine and voice. Its server is `assistPort`, and it runs apart
// from the other walks (android/ci/emulator).
package anarchy.app

import anarchy.app.alarms.Alarms
import anarchy.app.alarms.Ringing
import anarchy.app.assistant.AssistService
import anarchy.shared.contract.Commands
import anarchy.shared.state.newId
import anarchy.testing.keep
import anarchy.testing.shell
import anarchy.testing.until
import android.Manifest
import android.app.AlarmManager
import android.app.NotificationManager
import android.content.ComponentName
import android.service.voice.VoiceInteractionService
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.performScrollTo
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.rule.GrantPermissionRule
import androidx.test.uiautomator.By
import androidx.test.uiautomator.Until
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import java.util.regex.Pattern

private const val SETTINGS = "com.android.settings"

/** A timer of one minute, and the time the system takes to wake for it. */
private const val TIMER_MS = 100_000L

@RunWith(AndroidJUnit4::class)
class AssistantTest : Walking("assist") {
    @get:Rule
    val microphone: GrantPermissionRule = GrantPermissionRule.grant(Manifest.permission.RECORD_AUDIO)

    private val app get() = context.packageName
    private val manager get() = context.getSystemService(NotificationManager::class.java)
    private val clock get() = context.getSystemService(AlarmManager::class.java)

    /** Also when a step failed: the next walk starts at the screen that asks for a server. */
    @After
    fun out() {
        keepOpen(false)
        instrumentation.runOnMainSync { graph.leave() }
        shell("cmd role remove-role-holder android.app.role.ASSISTANT $app")
    }

    private fun chosen() = VoiceInteractionService.isActiveService(context, ComponentName(context, AssistService::class.java))

    @Test
    fun theButtonOfTheAssistantAndTheAlarms() {
        graph.guarded = false
        graph.choices.language("pt")
        wall.open()
        ActivityScenario.launch(MainActivity::class.java).use {
            comeInWithABot()
            voiceOn()
            beingChosen()
            theGesture()
            locked()
            alarms()
            leaving()
        }
    }

    private fun beingChosen() {
        tap(hasText(words.apps["apps"]!!))
        tap(hasContentDescription(words.settings))
        node(tag("assistant")).performScrollTo()
        await(hasText(words.app_assistantOff))
        picture("configuracoes-assistente")
        everythingIsNamed()
        // The row opens a page of Android, where the person chooses, and back returns.
        val recognizer = shell("settings get secure voice_recognition_service")
        press(tag("assistant"))
        assertTrue(device.wait(Until.hasObject(By.pkg(SETTINGS)), SHOWN_MS))
        shell("cmd role add-role-holder android.app.role.ASSISTANT $app")
        until("the app was not taken as assistant") { chosen() }
        device.pressBack()
        assertTrue(device.wait(Until.hasObject(By.pkg(app)), SHOWN_MS))
        await(hasText(words.app_assistantOn))
        picture("configuracoes-assistente-escolhido")
        // What writes down speech for the other apps stays as it was.
        assertEquals(recognizer, shell("settings get secure voice_recognition_service"))
        // Back to the apps, where the settings were opened from.
        goBack()
        tap(hasText(words.apps["inicio"]!!))
        await(tag("ask"))
    }

    /**
     * For a screen that is still coming from outside the app: while none is in front, asking what
     * is on it is an error and not yet an answer.
     */
    private fun arrives(matcher: SemanticsMatcher) =
        waitOnScreen("never ${matcher.description}") {
            try {
                compose.onAllNodes(matcher).fetchSemanticsNodes().isNotEmpty()
            } catch (none: IllegalStateException) {
                false
            }
        }

    /** Over another app: "Falar" listens at once, and back returns there. */
    private fun theGesture() {
        shell("am start -W -a android.settings.SETTINGS")
        assertTrue(device.wait(Until.hasObject(By.pkg(SETTINGS)), SHOWN_MS))
        shell("input keyevent KEYCODE_ASSIST")
        arrives(tag("recorder"))
        picture("assistente-ouvindo")
        device.pressBack()
        awaitGone(tag("recorder"))
        device.pressBack()
        assertTrue("back did not return to what was open", device.wait(Until.hasObject(By.pkg(SETTINGS)), SHOWN_MS))
        device.pressHome()
    }

    private fun locked() {
        shell("locksettings set-pin $PIN")
        shell("input keyevent KEYCODE_SLEEP")
        shell("input keyevent KEYCODE_WAKEUP")
        shell("input keyevent KEYCODE_ASSIST")
        val pin = By.pkg("com.android.systemui").clazz("android.widget.EditText")
        assertTrue("the phone did not ask to be unlocked", device.wait(Until.hasObject(pin), SHOWN_MS))
        // Nothing of the app is over the lock.
        assertFalse(device.hasObject(By.pkg(app)))
        // The screen is the one of the system: there is nothing of ours to take a picture of.
        keep("assistente-bloqueado", instrumentation.uiAutomation.takeScreenshot())
        // The field of the lock takes keys, not text put in it.
        shell("input text $PIN")
        shell("input keyevent KEYCODE_ENTER")
        arrives(tag("recorder"))
        device.pressBack()
        awaitGone(tag("recorder"))
        device.pressBack()
        shell("locksettings clear --old $PIN")
        comeBack()
        arrives(tag("ask"))
    }

    private fun alarms() {
        // As a new installation on this version of Android: not allowed until the person says.
        assertFalse(Alarms.exact(context))
        say("""tool alarm_set {"minutes":1,"label":"Chá"}""")
        await(hasText("does not let the app set alarms", substring = true))
        until("nothing leads to where it is allowed") { manager.activeNotifications.any { it.id == Ringing.NOTICE } }
        assertNull(clock.nextAlarmClock)
        shell("appops set $app SCHEDULE_EXACT_ALARM allow")
        until("still not allowed") { Alarms.exact(context) }
        manager.cancelAll()

        say("""tool alarm_set {"minutes":1,"label":"Chá"}""")
        await(hasText("It rings even with the app closed", substring = true))
        assertTrue("the clock of the system has no alarm", clock.nextAlarmClock != null)

        // Asked from elsewhere with the screen gone, over the link the app keeps.
        keepOpen(true)
        leaveTheScreen()
        val conversation = requireNotNull(state?.workspace?.conversations?.firstOrNull()).id
        elsewhere {
            tell(Commands.send(conversation, newId(), """tool alarm_set {"at":"07:30","label":"Feira"}""", false))
        }
        until("the alarm asked from elsewhere was not set") { Alarms.all(context).any { it.label == "Feira" } }
        keepOpen(false)

        // The first rings with no screen of the app and no link.
        until("the timer did not ring", TIMER_MS) {
            manager.activeNotifications.any { it.notification.extras.getString("android.title") == "Chá" }
        }
        shell("cmd statusbar expand-notifications")
        device.wait(Until.hasObject(By.text("Chá")), SHOWN_MS)
        keep("alarme-tocando", instrumentation.uiAutomation.takeScreenshot())
        val stop = By.text(Pattern.compile("(?i)${words.app_stopIt}"))
        requireNotNull(device.wait(Until.findObject(stop), SHOWN_MS)) { "no way to stop it" }.click()
        until("the alarm did not stop") {
            manager.activeNotifications.none { it.notification.extras.getString("android.title") == "Chá" }
        }
        shell("cmd statusbar collapse")
        comeBack()
        arrives(tag("ask"))

        say("""tool alarm_list {}""")
        await(hasText("Feira (id ", substring = true))
        val feira = Alarms.all(context).single().id
        say("""tool alarm_remove {"id":"$feira"}""")
        await(hasText("Taken away", substring = true))
        until("the clock still has it") { clock.nextAlarmClock == null }

        say("""tool alarm_set {"at":"07:30","label":"Feira"}""")
        until("the alarm was not set") { Alarms.all(context).isNotEmpty() }
    }

    /** What the server set goes with it. */
    private fun leaving() {
        instrumentation.runOnMainSync { graph.leave() }
        await(hasText(words.enter_title))
        assertTrue(Alarms.all(context).isEmpty())
        assertNull(clock.nextAlarmClock)
    }
}
