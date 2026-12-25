// A piece of a screen drawn by itself, to be pictured in light, dark and with letters twice as large.
package anarchy.app

import anarchy.shared.generated.PtWords
import anarchy.shared.look.AnarchyTheme
import anarchy.shared.look.LocalColors
import anarchy.testing.keep
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.test.SemanticsNodeInteraction
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.junit4.ComposeContentTestRule
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.unit.Density

private class Look(
    val theme: String,
    val letters: Float,
    val name: String,
)

private val LOOKS = listOf(Look("light", 1f, "claro"), Look("dark", 1f, "escuro"), Look("light", 2f, "letras-grandes"))

/** `prefix` begins the name of every picture. */
class Drawn(
    private val compose: ComposeContentTestRule,
    private val prefix: String,
) {
    private var look by mutableStateOf(LOOKS.first())
    var shown by mutableStateOf<@Composable () -> Unit>({})

    fun show() =
        compose.setContent {
            AnarchyTheme(look.theme, PtWords) {
                val system = LocalDensity.current
                CompositionLocalProvider(LocalDensity provides Density(system.density, look.letters)) {
                    Box(Modifier.fillMaxSize().background(LocalColors.current.window)) { shown() }
                }
            }
        }

    fun pictures(
        name: String,
        content: @Composable () -> Unit,
    ) {
        shown = content
        for (one in LOOKS) {
            look = one
            picture("$name-${one.name}", compose.onRoot())
        }
        look = LOOKS.first()
    }

    /** One node of what is shown, in light and in dark. */
    fun themes(
        name: String,
        node: () -> SemanticsNodeInteraction,
    ) {
        for (one in LOOKS.take(2)) {
            look = one
            picture("$name-${one.name}", node())
        }
    }

    private fun picture(
        name: String,
        node: SemanticsNodeInteraction,
    ) {
        compose.waitForIdle()
        keep("$prefix-$name", node.captureToImage().asAndroidBitmap())
    }
}
