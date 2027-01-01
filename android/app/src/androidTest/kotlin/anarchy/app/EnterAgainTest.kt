// Catches a screen that asks to sign in again and has nothing to press.
package anarchy.app

import anarchy.app.screens.EnterAgain
import anarchy.shared.generated.PtWords
import androidx.compose.foundation.layout.Column
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class EnterAgainTest {
    @get:Rule
    val compose = createComposeRule()

    private val drawn = Drawn(compose, "entrar-de-novo")
    private var pressed = 0

    @Test
    fun whatAsksToSignInAgainHasTheButtonForIt() {
        drawn.show()
        drawn.pictures("aviso") { Column { EnterAgain { pressed++ } } }
        compose.onNodeWithText(PtWords.app_account_again).assertExists()
        compose.onNodeWithText(PtWords.app_account_signIn).performClick()
        assertEquals(1, pressed)
    }
}
