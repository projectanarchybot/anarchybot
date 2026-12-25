// What the watch says when one of the three is too old, on the round screen, also with letters twice
// as large.
package anarchy.watch

import anarchy.shared.generated.PtWords
import anarchy.shared.look.LocalWords
import anarchy.testing.keep
import anarchy.watch.screens.PhoneOld
import anarchy.watch.screens.ServerOld
import anarchy.watch.screens.WatchOld
import anarchy.watch.ui.AsDrawn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.unit.Density
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class WatchVersionsTest {
    @get:Rule
    val compose = createComposeRule()

    private var letters by mutableStateOf(1f)
    private var shown by mutableStateOf<@Composable () -> Unit>({})

    @Test
    fun eachSaysWhatIsOldAndHasItsButton() {
        compose.setContent {
            val system = LocalDensity.current
            CompositionLocalProvider(LocalWords provides PtWords, LocalDensity provides Density(system.density, letters)) {
                AsDrawn { shown() }
            }
        }
        val screens =
            listOf<Triple<String, String, @Composable () -> Unit>>(
                Triple("relogio-antigo", PtWords.app_watch_openStore, { WatchOld() }),
                Triple("telefone-antigo", PtWords.app_watch_openOnPhone, { PhoneOld() }),
                Triple("servidor-antigo", PtWords.app_watch_openOnPhone, { ServerOld() }),
            )
        for ((name, button, screen) in screens) {
            shown = screen
            for ((size, suffix) in listOf(1f to "", 2f to "-letras-grandes")) {
                letters = size
                compose.waitForIdle()
                keep("versoes-$name$suffix", compose.onRoot().captureToImage().asAndroidBitmap())
                compose.onNodeWithText(button).performScrollTo()
            }
        }
    }
}
