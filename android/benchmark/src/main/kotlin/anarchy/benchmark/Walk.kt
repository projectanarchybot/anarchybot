// The way into the app and to a long conversation, by what is on screen, as a person would.
// `port` and `code` say where the server is.
package anarchy.benchmark

import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.uiautomator.By
import androidx.test.uiautomator.UiDevice
import androidx.test.uiautomator.Until
import java.util.regex.Pattern

const val APP = "io.github.projectanarchybot.anarchybot"
private const val SHOWN_MS = 20_000L
private const val LOOK_MS = 3_000L
private const val SAID = 12

private fun argument(name: String) = requireNotNull(InstrumentationRegistry.getArguments().getString(name)) { "give $name" }

fun UiDevice.find(id: String) = requireNotNull(wait(Until.findObject(By.res(id)), SHOWN_MS)) { "no $id on screen" }

/** Comes in and makes a bot, once: what is done stays for the next measure. */
fun UiDevice.comeIn() {
    if (wait(Until.hasObject(By.res(Pattern.compile("newBot|ask|messages"))), LOOK_MS)) return
    val where = "--es origin http://127.0.0.1:${argument("port")} --es code ${argument("code")}"
    executeShellCommand("am start -n $APP/anarchy.app.ComeByCode $where")
    // With a bot already there, home has the box to write in and nothing to make.
    wait(Until.hasObject(By.res(Pattern.compile("newBot|ask"))), SHOWN_MS)
    if (findObject(By.res("ask")) != null) return
    find("newBot").click()
    find("botName").text = "Nina"
    find("botDoes").text = "Ajuda"
    find("shape-arch").click()
    find("color-orange").click()
    find("createBot").click()
    find("ask")
}

/** Talks until there is more than a screen to scroll. */
fun UiDevice.fillAConversation() {
    repeat(SAID) { number ->
        find("ask").text = "echo " + "uma linha comprida de resposta $number ".repeat(12)
        find("send").click()
        // The first one leaves home for the conversation, which has a box of its own.
        find("messages")
        waitForIdle()
    }
}
