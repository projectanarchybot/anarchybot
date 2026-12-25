// What every walk through the app of the phone does, on top of the pieces of every walk.
package anarchy.app

import anarchy.shared.contract.Commands
import anarchy.shared.look.pageWordsOf
import anarchy.shared.state.newId
import anarchy.testing.Walk
import anarchy.testing.shell
import android.Manifest
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isEnabled
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTextInput
import androidx.test.rule.GrantPermissionRule
import kotlinx.serialization.json.JsonObjectBuilder
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonObject
import org.junit.After
import org.junit.Rule
import java.time.LocalDate

internal const val PIN = "1234"

abstract class Walking(
    of: String = "",
) : Walk(of),
    Reaching {
    @get:Rule
    val notices: GrantPermissionRule =
        GrantPermissionRule.grant(Manifest.permission.POST_NOTIFICATIONS)

    override val address get() = "http://127.0.0.1:$port"
    protected val pages get() = pageWordsOf(graph.language())

    @After
    fun unlock() {
        shell("locksettings clear --old $PIN")
    }

    /** Types the address of the server of this walk and its code, on the screen that asks for them. */
    protected fun enter() {
        node(tag("address")).performTextInput(address)
        node(tag("code")).performTextInput(argument("code"))
        press(hasText(words.enter_button))
    }

    /** From the form of a new bot: names it, picks its look and makes it. */
    protected fun makeBot() {
        node(tag("botName")).performTextInput("Nina")
        node(tag("botDoes")).performTextInput("Ajuda no dia a dia")
        node(tag("shape-arch")).performScrollTo().performClick()
        node(tag("color-orange")).performScrollTo().performClick()
    }

    /** From the screen that asks for a server to the home of a first bot. */
    protected fun comeInWithABot() {
        await(hasText(words.enter_title))
        enter()
        await(hasText(words.noBot_title))
        tap(hasText(words.createBot))
        makeBot()
        reach(tag("createBot"))
        await(tag("ask"))
    }

    /**
     * Pressed as a screen reader does, for a button just typed or scrolled to: the keyboard may still
     * be coming or changing, and a finger aimed at the button lands on what moves into its place.
     */
    protected fun press(matcher: SemanticsMatcher) {
        node(matcher and isEnabled()).performSemanticsAction(SemanticsActions.OnClick)
    }

    /** By the arrow on the screen: the back of the system first closes the keyboard, when there is one. */
    protected fun goBack() = tap(hasContentDescription(words.back))

    protected fun say(text: String) {
        node(tag("ask")).performTextInput(text)
        press(tag("send"))
    }

    /** Light and dark, beside which the pictures of the web at the same width are looked at. */
    protected fun picture(name: String) {
        for (theme in listOf("light", "dark")) {
            instrumentation.runOnMainSync { graph.choices.theme(theme) }
            keepScreen("$name-$theme")
        }
    }

    /** A button of a form or a sheet that may be below what shows of it. */
    protected fun reach(matcher: SemanticsMatcher) {
        node(matcher).performScrollTo()
        press(matcher)
    }

    protected fun largeAndBack(name: String) {
        shell("settings put system font_scale 2.0")
        compose.waitForIdle()
        picture("$name-letras-grandes")
        shell("settings put system font_scale 1.0")
        compose.waitForIdle()
    }
}

/** A thing of the lists, the money or the health, as a screen saves it. */
internal fun thing(
    kind: String,
    title: String,
    day: LocalDate? = null,
    list: String = "",
    everybody: Boolean = false,
    data: JsonObjectBuilder.() -> Unit = {},
) = Commands.saveItem(
    buildJsonObject {
        put("id", newId())
        put("version", 0)
        put("kind", kind)
        put("title", title)
        day?.let { put("date", it.toString()) }
        if (list.isNotEmpty()) put("list", list)
        if (everybody) put("everybody", true)
        putJsonObject("data", data)
    },
)
