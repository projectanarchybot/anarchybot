// A message dragged to the right is replied to, as "Responder" of its menu does. It gives way to the
// way back of the system, which begins at the edges, and to what scrolls sideways inside it.
package anarchy.app.screens

import anarchy.shared.generated.Icons
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import androidx.compose.animation.core.Animatable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.awaitHorizontalTouchSlopOrCancellation
import androidx.compose.foundation.gestures.horizontalDrag
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.systemGestures
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChange
import androidx.compose.ui.layout.onPlaced
import androidx.compose.ui.layout.positionInWindow
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import kotlin.math.roundToInt

private val FARTHEST = 72.dp
private val ENOUGH = 56.dp

@Composable
fun SwipeToReply(
    onReply: () -> Unit,
    content: @Composable () -> Unit,
) {
    val colors = LocalColors.current
    val moved = remember { Animatable(0f) }
    val scope = rememberCoroutineScope()
    val reply by rememberUpdatedState(onReply)
    val density = LocalDensity.current
    val direction = LocalLayoutDirection.current
    val gestures = WindowInsets.systemGestures
    val window = LocalWindowInfo.current
    val start = remember { floatArrayOf(0f) }
    Box(
        Modifier
            .onPlaced { start[0] = it.positionInWindow().x }
            .pointerInput(Unit) {
                awaitEachGesture {
                    val down = awaitFirstDown(requireUnconsumed = false)
                    val x = start[0] + down.position.x
                    val edge = gestures.getRight(density, direction)
                    if (x < gestures.getLeft(density, direction) || x > window.containerSize.width - edge) return@awaitEachGesture
                    var far = 0f
                    val dragged =
                        awaitHorizontalTouchSlopOrCancellation(down.id) { change, over ->
                            if (over > 0) {
                                change.consume()
                                far = over
                            }
                        } ?: return@awaitEachGesture
                    val most = FARTHEST.toPx()

                    fun follow() {
                        scope.launch { moved.snapTo(far.coerceIn(0f, most)) }
                    }
                    follow()
                    val lifted =
                        horizontalDrag(dragged.id) {
                            far += it.positionChange().x
                            it.consume()
                            follow()
                        }
                    if (lifted && far >= ENOUGH.toPx()) reply()
                    scope.launch { moved.animateTo(0f) }
                }
            },
        Alignment.CenterStart,
    ) {
        Icon(Icons.cornerUpLeft, colors.muted, Modifier.graphicsLayer { alpha = moved.value / ENOUGH.toPx() }, size = 20.dp)
        Box(Modifier.offset { IntOffset(moved.value.roundToInt(), 0) }) { content() }
    }
}
