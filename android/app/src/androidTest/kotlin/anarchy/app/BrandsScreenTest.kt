// The places that name a company, drawn by themselves with each mark and with none, in light, dark and
// with letters twice as large. It catches a picture the phone cannot open and a name left without room.
package anarchy.app

import anarchy.app.screens.AccountCard
import anarchy.app.screens.AccountRow
import anarchy.app.screens.ElsewhereLine
import anarchy.app.screens.EnginePick
import anarchy.app.ui.Card
import anarchy.app.ui.Tag
import anarchy.shared.contract.AccountLimit
import anarchy.shared.contract.LimitWindow
import anarchy.shared.look.brandOf
import anarchy.shared.look.pageWordsOf
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.unit.dp
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

private val SAID = pageWordsOf("pt-BR")

private val ACCOUNTS =
    listOf(
        AccountLimit("1", engine = "claude", name = "Pessoal", inUse = true, windows = listOf(LimitWindow(usedPercent = 20.0))),
        AccountLimit("2", engine = "codex", name = "Pessoal", windows = listOf(LimitWindow(usedPercent = 75.0))),
        AccountLimit("3", name = "OpenRouter", address = "https://openrouter.ai/api/v1", keyEnd = "4f2a"),
        AccountLimit("4", name = "Casa", address = "https://models.example.com/v1", keyEnd = "9c1d"),
    )

@RunWith(AndroidJUnit4::class)
class BrandsScreenTest {
    @get:Rule
    val compose = createComposeRule()

    @Test
    fun eachCompanyIsToldByItsOwnMark() {
        val drawn = Drawn(compose, "marcas")
        drawn.show()
        drawn.pictures("contas") {
            Page {
                Card {
                    for (engine in listOf("claude" to "Claude, Pessoal", "codex" to "Codex, Pessoal")) {
                        AccountRow(brandOf(engine.first), engine.second, SAID.accounts_login, null) {
                            Tag(SAID.accounts_inUse, "green")
                        }
                    }
                }
                Card { EnginePick(listOf("claude" to "Claude", "codex" to "Codex"), "claude", tools = 0) {} }
                Card {
                    ElsewhereLine("google-drive", "Google Drive", SAID.shelf_link) {}
                    ElsewhereLine("onedrive", "OneDrive", SAID.shelf_link) {}
                }
            }
        }
        compose.onNodeWithText("Google Drive").assertExists()
        drawn.pictures("limites") {
            Page { ACCOUNTS.forEach { AccountCard(SAID, it) {} } }
        }
        compose.onNodeWithText("OpenRouter").assertExists()
    }
}

@Composable
private fun Page(content: @Composable () -> Unit) =
    Column(Modifier.padding(16.dp), Arrangement.spacedBy(14.dp)) { content() }
