// An answer of a bot that proposes a widget, dragged to be replied to, and the same conversation on
// a screen made the size of a tablet and of a phone that unfolded.
package anarchy.app

import anarchy.testing.shell
import anarchy.testing.until
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipeRight
import androidx.core.content.pm.ShortcutManagerCompat
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.After
import org.junit.Test
import org.junit.runner.RunWith

private const val OFFERS = """tool answer_card {"widget":"parcel","title":"Chega hoje","text":"Saiu às 9:20"}"""

@RunWith(AndroidJUnit4::class)
class TabletTest : Walking("tablet") {
    @After
    fun theSizeItHad() {
        shell("wm size reset")
        shell("wm density reset")
    }

    @Test
    fun anAnswerIsDraggedAWidgetIsOfferedAndATabletShowsTwoColumns() {
        graph.guarded = false
        graph.choices.language("pt")
        wall.open()
        ActivityScenario.launch(MainActivity::class.java).use {
            comeInWithABot()
            say(OFFERS)
            await(tag("offeredWidget"))
            picture("celular-quadro")

            until("the system was not told of the bot") {
                ShortcutManagerCompat.getDynamicShortcuts(context).any { it.shortLabel == "Nina" }
            }

            node(tag("offeredWidget")).performTouchInput { swipeRight(startX = width * 0.2f, endX = width * 1.5f) }
            await(hasContentDescription(pages.conversing_drop))
            picture("celular-respondendo")
            tap(hasContentDescription(pages.conversing_drop))

            // The same activity, as when a phone is unfolded: what was open stays open.
            for ((name, size, density) in listOf(Triple("dobravel", "2208x1840", 420), Triple("tablet", "1600x2560", 320))) {
                shell("wm size $size")
                shell("wm density $density")
                await(tag("listColumn"))
                await(tag("offeredWidget"))
                picture("$name-duas-colunas")
            }
            theSizeItHad()
            awaitGone(tag("listColumn"))

            tap(hasText(words.app_pinNot))
            awaitGone(tag("offeredWidget"))
        }
    }
}
