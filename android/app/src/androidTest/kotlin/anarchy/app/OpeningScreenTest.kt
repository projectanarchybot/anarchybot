// The opening over a screen, instant by instant, with what is under it answering meanwhile.
package anarchy.app

import anarchy.app.ui.Button
import anarchy.app.ui.Opening
import anarchy.shared.generated.OpeningValues
import anarchy.shared.generated.PtWords
import anarchy.shared.look.AnarchyTheme
import anarchy.shared.look.LocalColors
import anarchy.testing.keep
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/** The instants of which there are pictures, beside which those of the web are looked at. */
private val INSTANTS = listOf(0L, 60L, 120L, 180L)

/** The frames before the first of the way: the two the opening waits for and the one the way starts on. */
private const val BEFORE = 3

@RunWith(AndroidJUnit4::class)
class OpeningScreenTest {
    @get:Rule
    val compose = createComposeRule()

    private var theme by mutableStateOf("light")
    private var moving by mutableStateOf(true)
    private var pressed = 0
    private var over = false

    private fun show() {
        compose.mainClock.autoAdvance = false
        compose.setContent {
            AnarchyTheme(theme, PtWords) {
                key(theme, moving) {
                    Box(Modifier.fillMaxSize().background(LocalColors.current.window), Alignment.Center) {
                        // In the middle, where the ring shows the screen first.
                        Button(PtWords.back, { pressed++ })
                        Opening({}, moving) { over = true }
                    }
                }
            }
        }
    }

    @Test
    fun opensOutOfTheLogoWithTheScreenUnderItAnswering() {
        show()
        for (look in listOf("light", "dark")) {
            theme = look
            over = false
            repeat(BEFORE) { compose.mainClock.advanceTimeByFrame() }
            var at = 0L
            for (instant in INSTANTS) {
                compose.mainClock.advanceTimeBy(instant - at)
                at = instant
                keep("abertura-$look-$instant", compose.onRoot().captureToImage().asAndroidBitmap())
            }
            val before = pressed
            compose.onNodeWithText(PtWords.back).performClick()
            compose.runOnIdle { assertEquals("the screen under it did not answer", before + 1, pressed) }
            assertEquals("it was over too soon", false, over)
            compose.mainClock.advanceTimeBy(OpeningValues.DURATION.toLong())
            compose.runOnIdle { assertEquals("it is still there", true, over) }
        }
    }

    @Test
    fun withLessMotionTheLogoOnlyGivesPlaceToTheScreen() {
        moving = false
        show()
        repeat(BEFORE) { compose.mainClock.advanceTimeByFrame() }
        compose.mainClock.advanceTimeBy(OpeningValues.FADE / 2L)
        keep("abertura-light-sem-movimento", compose.onRoot().captureToImage().asAndroidBitmap())
        assertEquals(false, over)
        compose.mainClock.advanceTimeBy(OpeningValues.FADE.toLong())
        compose.runOnIdle { assertEquals(true, over) }
    }
}
