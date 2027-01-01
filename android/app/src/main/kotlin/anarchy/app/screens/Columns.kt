// On a tablet, and on a phone that folds once it is open, the list of conversations stays beside the
// conversation. A fold that stands upright is where the two meet, so that nothing is cut by it.
package anarchy.app.screens

import anarchy.app.MainActivity
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.onPlaced
import androidx.compose.ui.layout.positionInWindow
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import androidx.window.layout.FoldingFeature
import androidx.window.layout.WindowInfoTracker
import kotlinx.coroutines.flow.map

/** The narrowest screen with room for two: a phone lying on its side is not one of them. */
private const val TABLET_DP = 600

private val LIST = 360.dp

@Composable
fun twoColumns(): Boolean = LocalConfiguration.current.smallestScreenWidthDp >= TABLET_DP

@Composable
fun TwoColumns(
    activity: MainActivity,
    list: @Composable () -> Unit,
    beside: @Composable () -> Unit,
) {
    val fold by remember(activity) {
        WindowInfoTracker.getOrCreate(activity).windowLayoutInfo(activity).map { layout ->
            layout.displayFeatures
                .filterIsInstance<FoldingFeature>()
                .firstOrNull { it.orientation == FoldingFeature.Orientation.VERTICAL }
        }
    }.collectAsState(null)
    var left by remember { mutableFloatStateOf(0f) }
    val density = LocalDensity.current
    val bounds = fold?.bounds
    // The fold is told where it is in the window, and the columns begin where the insets let them.
    val first = bounds?.let { with(density) { (it.left - left).toDp() } } ?: LIST
    val hinge = bounds?.let { with(density) { it.width().toDp() } } ?: 0.dp
    Row(Modifier.fillMaxSize().onPlaced { left = it.positionInWindow().x }) {
        Column(Modifier.width(first).fillMaxHeight().testTag("listColumn")) { list() }
        Spacer(Modifier.width(hinge))
        Box(Modifier.weight(1f).fillMaxHeight().testTag("talkColumn")) { Column { beside() } }
    }
}
