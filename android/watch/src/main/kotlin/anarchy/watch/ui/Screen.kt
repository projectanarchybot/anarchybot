// The round screen. Everything is measured as it was drawn: on a circle of 316 units, whatever the
// size of the watch, with the letters growing as the person asked of the system.
package anarchy.watch.ui

import anarchy.shared.generated.DarkPalette
import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.wear.compose.foundation.rotary.RotaryScrollableDefaults
import androidx.wear.compose.foundation.rotary.rotaryScrollable

private const val DRAWN = 316f

/** The colours of the dark theme of the web, which the watch always has. */
val Colors = DarkPalette

/** The round screen of the drawings is black, darker than the dark theme of the web. */
val Black = Color.Black

@Composable
fun AsDrawn(content: @Composable () -> Unit) {
    val width = LocalContext.current.resources.displayMetrics.widthPixels
    val fontScale = LocalDensity.current.fontScale
    CompositionLocalProvider(LocalDensity provides Density(width / DRAWN, fontScale), content = content)
}

/**
 * One screen: its pieces in the middle, `gap` apart. What does not fit, by the size of the letters or
 * the number of rows, is scrolled by the finger or by turning the bezel.
 */
@Composable
fun Screen(
    gap: Dp = 8.dp,
    side: Dp = 38.dp,
    state: ScrollState = rememberScrollState(),
    /** What a touch anywhere does, said by `tapLabel`. */
    tap: (() -> Unit)? = null,
    tapLabel: String? = null,
    content: @Composable ColumnScope.() -> Unit,
) {
    val focus = remember { FocusRequester() }
    BoxWithConstraints(Modifier.fillMaxSize().background(Black)) {
        Column(
            Modifier
                .fillMaxWidth()
                .rotaryScrollable(RotaryScrollableDefaults.behavior(state), focus)
                .verticalScroll(state)
                .then(if (tap == null) Modifier else Modifier.clickable(onClickLabel = tapLabel, onClick = tap))
                .heightIn(min = maxHeight)
                .padding(horizontal = side, vertical = 26.dp),
            verticalArrangement = Arrangement.spacedBy(gap, Alignment.CenterVertically),
            horizontalAlignment = Alignment.CenterHorizontally,
            content = content,
        )
    }
    LaunchedEffect(Unit) { focus.requestFocus() }
}
