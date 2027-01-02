// Signing in by a code the maker gives, as the sheet of an account shows it. It catches the person
// being left to copy a code by itself and then find the page, or to carry one the page already has.
package anarchy.app

import anarchy.app.screens.CodeSteps
import anarchy.shared.contract.AccountEntry
import androidx.compose.foundation.layout.Column
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

private val TYPED = AccountEntry("a", "waiting", "https://auth.openai.com/codex/device", "KD7F-4MQ2R")
private val CARRIED =
    AccountEntry("b", "waiting", "https://www.kimi.com/code?user_code=WXYZ-9K2Q", "WXYZ-9K2Q", codeCarried = true)

@RunWith(AndroidJUnit4::class)
class CodeStepsTest {
    @get:Rule
    val compose = createComposeRule()

    private val drawn = Drawn(compose, "codigo-da-conta")
    private val done = mutableListOf<String>()

    private fun steps(entry: AccountEntry) {
        drawn.shown = { Column { CodeSteps(entry, { done += "copied $it" }, { done += "opened" }) } }
    }

    @Test
    fun oneButtonCopiesAndOpensAndACarriedCodeIsNotCopied() {
        drawn.show()
        drawn.pictures("copiar") { Column { CodeSteps(TYPED, {}, {}) } }
        drawn.pictures("no-endereco") { Column { CodeSteps(CARRIED, {}, {}) } }
        steps(TYPED)
        compose.onNodeWithText("Copiar código e abrir openai.com").performClick()
        steps(CARRIED)
        compose.onNodeWithText("Abrir kimi.com").performClick()
        compose.runOnIdle { assertEquals(listOf("copied KD7F-4MQ2R", "opened", "opened"), done) }
    }
}
