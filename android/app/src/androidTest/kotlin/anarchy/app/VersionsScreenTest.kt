// The card of the versions and the two screens of "Atualize", as each state leaves them, in light,
// dark and with letters twice as large.
package anarchy.app

import anarchy.app.screens.AppOld
import anarchy.app.screens.Buttons
import anarchy.app.screens.ServerOld
import anarchy.app.screens.VersionCard
import anarchy.app.screens.Versions
import anarchy.app.update.ChangeNote
import anarchy.app.update.Changes
import anarchy.app.update.Offer
import anarchy.app.update.Stage
import anarchy.app.update.Trouble
import anarchy.app.update.isNewer
import anarchy.shared.generated.PtWords
import anarchy.shared.look.pageWordsOf
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.isDialog
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.unit.dp
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

private const val SIZE = 39_000_000L
private val PAGES = pageWordsOf("pt-BR")

private val OFFER =
    Offer(
        "1.5.0",
        SIZE,
        "",
        Changes(
            pt =
                listOf(
                    ChangeNote("calendar", "Agenda da casa", "Os compromissos de todos num lugar só."),
                    ChangeNote("mic", "Falar sem tocar", "Diga o que precisa com as mãos ocupadas."),
                ),
        ),
    )

private val MINE = Versions("1.4.2", OFFER, ready = true, server = "1.5.0")

/** What each state of the card is, by the name of its picture. */
private val CARDS =
    listOf(
        "pronta" to MINE,
        "em-dia" to Versions("1.5.0", OFFER, server = "1.5.0"),
        "baixando" to MINE.copy(stage = Stage.Downloading(SIZE / 3, SIZE)),
        "rede-paga" to MINE.copy(stage = Stage.Metered(SIZE)),
        "permissao" to MINE.copy(stage = Stage.Permission),
        "sem-rede" to MINE.copy(stage = Stage.Failed(Trouble.Network)),
        "sem-espaco" to MINE.copy(stage = Stage.Failed(Trouble.NoRoom, SIZE * 3)),
        "recusado" to MINE.copy(stage = Stage.Failed(Trouble.Refused)),
        "proibido" to MINE.copy(stage = Stage.Failed(Trouble.Forbidden)),
    )

@RunWith(AndroidJUnit4::class)
class VersionsScreenTest {
    @get:Rule
    val compose = createComposeRule()

    private val drawn = Drawn(compose, "versoes")
    private val pressed = mutableListOf<String>()
    private val buttons =
        Buttons(
            { pressed += if (it) "agreed" else "update" },
            { pressed += "stop" },
            { pressed += "allow" },
            { pressed += "dismiss" },
        )

    private fun press(text: String) = compose.onNodeWithText(text).performClick()

    @Test
    fun theCardSaysHowThingsStandAndItsButtonsAnswer() {
        drawn.show()
        for ((name, versions) in CARDS) {
            drawn.pictures(name) {
                Box(Modifier.verticalScroll(rememberScrollState()).padding(16.dp)) { VersionCard(versions, buttons) }
            }
        }
        drawn.shown = { Box(Modifier.verticalScroll(rememberScrollState())) { VersionCard(MINE, buttons) } }
        press(PtWords.app_version_update)
        drawn.shown = { VersionCard(MINE.copy(stage = Stage.Downloading(1, SIZE)), buttons) }
        press(PtWords.app_version_stop)
        drawn.shown = { VersionCard(MINE.copy(stage = Stage.Metered(SIZE)), buttons) }
        press(PtWords.app_version_download)
        compose.runOnIdle { assertEquals(listOf("update", "stop", "agreed"), pressed) }
    }

    @Test
    fun whatChangedOpensInAWindowThatUpdatesFromThere() {
        drawn.show()
        drawn.shown = { VersionCard(MINE, buttons) }
        press(PAGES.general_changed)
        drawn.themes("mudou") { compose.onNode(isDialog()) }
        compose.onNodeWithText(PAGES.general_update).performClick()
        compose.runOnIdle { assertEquals(listOf("update"), pressed) }
    }

    @Test
    fun theScreensOfUpdatingAlwaysHaveAWayOut() {
        drawn.show()
        drawn.pictures("app-antigo") { AppOld(MINE, buttons) }
        drawn.pictures("servidor-antigo") { ServerOld("Casa", owner = true, asked = null, late = false) { pressed += "server" } }
        drawn.pictures("servidor-atualizando") { ServerOld("Casa", owner = true, asked = 202, late = false) {} }
        drawn.pictures("servidor-de-outra-pessoa") { ServerOld(null, owner = false, asked = null, late = false) {} }
        drawn.shown = { ServerOld("Casa", owner = true, asked = 409, late = false) { pressed += "server" } }
        compose.onNodeWithText(PtWords.app_version_serverBusy).assertExists()
        press(PtWords.app_version_updateServer)
        compose.runOnIdle { assertEquals(listOf("server"), pressed) }
    }

    @Test
    fun onlyALaterVersionIsNewer() {
        assertTrue(isNewer("1.5.0", "1.4.2"))
        assertTrue(isNewer("1.10.0", "1.9.9"))
        assertFalse(isNewer("1.4.2", "1.4.2"))
        assertFalse(isNewer("1.4.2", "1.5.0"))
        assertFalse(isNewer("test", "1.5.0"))
    }
}
