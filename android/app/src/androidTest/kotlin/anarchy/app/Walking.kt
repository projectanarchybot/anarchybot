// A walk through the screens of this app, on an emulator, against the real server with the imitated
// engine.
package anarchy.app

import anarchy.testing.Walk
import anarchy.testing.argument
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isEnabled
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTextInput

abstract class Walking :
    Walk(),
    Reaching {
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

    /** Types the address and the code of the server on the screen of coming in. */
    protected fun typeTheWayIn() {
        node(tag("address")).performTextInput(address)
        node(tag("code")).performTextInput(argument("code"))
        press(hasText(words.enter_button))
    }
}
