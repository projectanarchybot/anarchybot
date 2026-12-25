// The card of what a form brought, which only arrives from a page of outside: drawn by itself.
package anarchy.app

import anarchy.app.screens.FormCard
import anarchy.shared.contract.Agent
import anarchy.shared.contract.ArrivedForm
import anarchy.shared.contract.FormAnswer
import anarchy.shared.contract.Workspace
import anarchy.shared.state.TeamState
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.unit.dp
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

private const val NEED = "Um orçamento para pintar a sala e o corredor, de preferência ainda este mês."

@RunWith(AndroidJUnit4::class)
class FormCardScreenTest {
    @get:Rule
    val compose = createComposeRule()

    @Test
    fun whatAFormBroughtIsSaidOnACard() {
        val drawn = Drawn(compose, "cartao")
        drawn.show()
        val state = TeamState(workspace = Workspace(agents = listOf(Agent("nina", "Nina", shape = "arch", color = "orange"))))
        val answers =
            listOf(
                FormAnswer("Nome", "text", "Marina"),
                FormAnswer("Quando", "date", "2026-12-28"),
                FormAnswer("O que precisa", "long", NEED),
            )
        val form = ArrivedForm("Pedido de orçamento", "Marina", "nina", answers)
        drawn.pictures("formulario") {
            Box(Modifier.verticalScroll(rememberScrollState()).padding(16.dp)) { FormCard(state, form, 0, running = false) }
        }
        compose.onNodeWithText(NEED).assertExists()
    }
}
