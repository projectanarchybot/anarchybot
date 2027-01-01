// The faces of the bots, the icons and the mark, drawn as the web draws them.
package anarchy.shared.look

import anarchy.shared.generated.Art
import anarchy.shared.generated.Bodies
import anarchy.shared.generated.Eyes
import anarchy.shared.generated.EyesByState
import anarchy.shared.generated.MarkDots
import android.os.PowerManager
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.keyframes
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.State
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathFillType
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.CanvasDrawScope
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import java.util.concurrent.ConcurrentHashMap
import androidx.compose.ui.graphics.Canvas as PictureCanvas

private const val GRID = 40f
private val DARK_PIECE = Color(0xFF0B0C0E)
private const val SIGN_WIDTH = 4.4f

// Pictures are also drawn away from the thread of the screen.
private val parsed = ConcurrentHashMap<String, Path>()

/** Each drawing is read once, however many times it is on screen. */
private fun pathOf(
    data: String,
    fill: PathFillType = PathFillType.NonZero,
): Path = parsed.getOrPut("$fill$data") { PathParser().parsePathString(data).toPath().apply { fillType = fill } }

private fun DrawScope.onGrid(
    grid: Float,
    draw: DrawScope.() -> Unit,
) = scale(size.minDimension / grid, pivot = Offset.Zero, block = draw)

/** Without a colour of its own it is drawn in `ink`, and the piece shows what is behind. */
@Composable
fun Icon(
    art: Art,
    ink: Color,
    modifier: Modifier = Modifier,
    size: Dp = 18.dp,
    lit: Boolean = false,
) {
    Canvas(modifier.size(size)) { onGrid(GRID) { icon(art, ink, lit) } }
}

private fun DrawScope.icon(
    art: Art,
    ink: Color,
    lit: Boolean,
) {
    val sign = art.sign
    if (sign != null) {
        drawPath(pathOf(sign), ink, style = Stroke(SIGN_WIDTH, cap = StrokeCap.Round, join = StrokeJoin.Round))
        return
    }
    drawPath(pathOf(art.parts), ink)
    if (lit) {
        drawPath(pathOf(art.body), ink)
        drawPath(pathOf(art.piece), DARK_PIECE)
        drawPath(pathOf(art.mark), Color.White)
    } else {
        drawPath(pathOf(art.body, PathFillType.EvenOdd), ink)
        // As on the web, where only the piece is put away when the icon is not lit.
        drawPath(pathOf(art.mark), ink)
    }
}

private val STILL: State<Float> = mutableFloatStateOf(0f)

/** How the eyes move in this state: a blink, or a look that follows a line while working. */
@Composable
private fun movement(state: String?): State<Float> {
    if (state == null || state == "resting") return STILL
    // "Economia" of the system: the eyes stay still.
    val context = LocalContext.current
    if (remember { context.getSystemService(PowerManager::class.java).isPowerSaveMode }) return STILL
    val clock = rememberInfiniteTransition(label = "eyes")
    return if (state == "working") {
        clock.animateFloat(-1.5f, 1.5f, infiniteRepeatable(tween(2400), RepeatMode.Reverse), label = "read")
    } else {
        clock.animateFloat(
            1f,
            1f,
            infiniteRepeatable(
                keyframes {
                    durationMillis = 6000
                    1f at 5640 using LinearEasing
                    0.12f at 5820
                },
            ),
            label = "blink",
        )
    }
}

/** A bot, in a square of `size`. `state` is what its eyes say; without one it only looks. */
@Composable
fun BotFace(
    shape: String,
    tone: Color,
    modifier: Modifier = Modifier,
    size: Dp = 36.dp,
    state: String? = null,
) {
    val eyes = remember(state) { EyesByState[state] ?: EyesByState.getValue("listening") }
    val move by movement(state)
    Canvas(modifier.size(size)) { onGrid(GRID) { face(shape, tone, eyes, size.value, state, move) } }
}

/** Only the body of a bot, without its face, as the echoes of who speaks. */
@Composable
fun BotBody(
    shape: String,
    tone: Color,
    modifier: Modifier = Modifier,
    size: Dp = 36.dp,
) {
    Canvas(modifier.size(size)) { onGrid(GRID) { body(shape, tone) } }
}

private fun DrawScope.body(
    shape: String,
    tone: Color,
) = drawPath(pathOf(Bodies[shape] ?: Bodies.getValue("petals")), tone)

private fun DrawScope.face(
    shape: String,
    tone: Color,
    eyes: Eyes,
    shownAt: Float,
    state: String?,
    move: Float,
) {
    body(shape, tone)
    drawRoundRect(DARK_PIECE, Offset(6.8f, 12f), Size(26.4f, 14.4f), CornerRadius(7.2f))
    look(eyes, shownAt, state, move)
}

private fun picture(
    px: Int,
    grid: Float = GRID,
    draw: DrawScope.() -> Unit,
): ImageBitmap {
    val made = ImageBitmap(px, px)
    val side = Size(px.toFloat(), px.toFloat())
    CanvasDrawScope().draw(Density(1f), LayoutDirection.Ltr, PictureCanvas(made), side) { onGrid(grid, draw) }
    return made
}

/** A bot as a picture, for what the system draws: notices, widgets, the car and the audio. */
fun facePicture(
    shape: String,
    tone: Color,
    px: Int,
    state: String = "listening",
): ImageBitmap =
    picture(px) {
        // A picture does not move: the eyes are as they are between two blinks.
        val move = if (state == "working") 0f else 1f
        val eyes = EyesByState[state] ?: EyesByState.getValue("listening")
        face(shape, tone, eyes, px.toFloat(), state.takeUnless { it == "resting" }, move)
    }

fun iconPicture(
    art: Art,
    tone: Color,
    px: Int,
    lit: Boolean = true,
): ImageBitmap = picture(px) { icon(art, tone, lit) }

fun markPicture(
    ink: Color,
    tone: (String) -> Color,
    px: Int,
): ImageBitmap = picture(px, MARK_GRID) { mark(ink, tone) }

private fun DrawScope.look(
    eyes: Eyes,
    shownAt: Float,
    state: String?,
    move: Float,
) {
    // Fine lines are never thinner than a pixel and a half on screen.
    val width = if (eyes.least) maxOf(eyes.width, 60f / shownAt) else eyes.width
    val path = pathOf(eyes.path)
    val style = if (width > 0f) Stroke(width, cap = StrokeCap.Round) else null
    val draw: DrawScope.() -> Unit = { if (style == null) drawPath(path, eyes.color) else drawPath(path, eyes.color, style = style) }
    when (state) {
        null, "resting" -> draw()
        "working" -> translate(left = move, block = draw)
        else -> scale(1f, move, pivot = path.getBounds().center, block = draw)
    }
}

/** Five that work together, and nobody at the top. */
@Composable
fun Mark(
    ink: Color,
    tone: (String) -> Color,
    modifier: Modifier = Modifier,
    size: Dp = 52.dp,
) {
    Canvas(modifier.size(size)) { onGrid(MARK_GRID) { mark(ink, tone) } }
}

private fun DrawScope.mark(
    ink: Color,
    tone: (String) -> Color,
) = translate(-MARK_EDGE, -MARK_EDGE) {
    MarkDots.forEach { dot ->
        val center = Offset(dot.x, dot.y)
        if (dot.stroke > 0f) {
            drawCircle(ink, dot.radius, center, style = Stroke(dot.stroke))
        } else {
            drawCircle(tone(dot.color), dot.radius, center)
        }
    }
}

internal const val MARK_GRID = 88f
internal const val MARK_EDGE = 4f
