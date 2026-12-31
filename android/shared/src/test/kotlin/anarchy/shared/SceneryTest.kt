package anarchy.shared

import anarchy.shared.contract.Background
import anarchy.shared.contract.KeptPhoto
import anarchy.shared.generated.DarkMenuInDark
import anarchy.shared.generated.DarkMenuInLight
import anarchy.shared.generated.LightMenuInDark
import anarchy.shared.generated.LightMenuInLight
import anarchy.shared.generated.SceneLooks
import anarchy.shared.look.hexColor
import anarchy.shared.look.isNight
import anarchy.shared.look.menuColor
import anarchy.shared.look.sceneOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.luminance
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test

private fun contrast(
    one: Color,
    other: Color,
): Float {
    val (low, high) = listOf(one.luminance(), other.luminance()).sorted()
    return (high + 0.05f) / (low + 0.05f)
}

/** Between two colours as a screen mixes them, part by part. */
private fun mixed(
    from: Color,
    to: Color,
    share: Float,
) = Color(
    from.red + (to.red - from.red) * share,
    from.green + (to.green - from.green) * share,
    from.blue + (to.blue - from.blue) * share,
)

class SceneryTest {
    /** Catches a colour of the menu that what is written on it cannot be read over. */
    @Test
    fun whatIsWrittenOnTheMenuReads() {
        for ((scene, looks) in SceneLooks) {
            for (look in looks) {
                val palettes =
                    if (look.light) listOf(LightMenuInLight, LightMenuInDark) else listOf(DarkMenuInLight, DarkMenuInDark)
                for (palette in palettes) {
                    for (behind in listOf(look.menu, look.end)) {
                        assertTrue("$scene ink", contrast(palette.ink, behind) >= 4.5f)
                        assertTrue("$scene muted", contrast(palette.muted, behind) >= 4.5f)
                    }
                }
            }
        }
    }

    /** Catches the name at the top being lost in the sky. The sky of a photo is only seen until there is one. */
    @Test
    fun theNameReadsOverTheSky() {
        for ((scene, looks) in SceneLooks - "photo") {
            for (look in looks) {
                for (down in listOf(0.25f, 0.4f, 0.5f)) {
                    val sky = mixed(look.skyTop, look.skyFoot, down)
                    assertTrue("$scene ${contrast(look.ink, sky)}", contrast(look.ink, sky) >= 4.5f)
                }
            }
        }
    }

    /** Catches a photo leaving a menu too light for its words, as a white one would. */
    @Test
    fun theMenuOverAPhotoIsDarkEnough() {
        for (point in listOf(0xFFFFFFFF, 0xFF000000, 0xFFFFE000, 0xFF80C0FF)) {
            val menu = requireNotNull(hexColor(menuColor(IntArray(1024) { point.toInt() })))
            // As much of white as the glass of the menu may have behind it.
            val behind = mixed(menu, Color.White, 0.15f)
            assertTrue("$point", contrast(DarkMenuInDark.muted, behind) >= 4.4f)
        }
    }

    @Test
    fun theNightIsByTheClockOrByTheTheme() {
        assertTrue(isNight(byHour = true, dark = false, hour = 5))
        assertEquals(false, isNight(byHour = true, dark = true, hour = 6))
        assertTrue(isNight(byHour = true, dark = false, hour = 18))
        assertTrue(isNight(byHour = false, dark = true, hour = 12))
        assertEquals(false, isNight(byHour = false, dark = false, hour = 0))
    }

    /** Catches a day landing on the photo of who has none, or two days in a row on the same scene. */
    @Test
    fun oneSceneADayAndAPhotoOnlyWhenThereIsOne() {
        val daily = Background(daily = true)
        assertEquals("sea", sceneOf(daily.copy(daily = false, scene = "sea"), 3))
        val without = (0L until 30).map { sceneOf(daily, it) }
        assertTrue("photo" !in without)
        without.zipWithNext { one, next -> assertNotEquals(one, next) }
        val with = (0L until 30).map { sceneOf(daily.copy(photo = KeptPhoto("#112233", 1)), it) }
        assertTrue("photo" in with)
    }
}
