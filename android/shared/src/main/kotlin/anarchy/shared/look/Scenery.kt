// The scenes of the background: which one is on, and each drawn once into a picture. Their shapes are those of the web,
// which native/scenes.mjs takes from it into a resource, and the rules are those of web/src/scene.
package anarchy.shared.look

import anarchy.shared.R
import anarchy.shared.contract.Background
import anarchy.shared.contract.Wire
import anarchy.shared.generated.Palette
import anarchy.shared.generated.PhotoLimits
import anarchy.shared.generated.SceneFrame
import anarchy.shared.generated.SceneLook
import anarchy.shared.generated.SceneLooks
import android.content.Context
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.drawscope.CanvasDrawScope
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.LayoutDirection
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.MapSerializer
import kotlinx.serialization.builtins.serializer
import kotlin.math.floor
import kotlin.math.max
import kotlin.math.pow
import kotlin.math.roundToInt
import androidx.compose.ui.graphics.Canvas as PictureCanvas

private const val FIRST_HOUR_OF_DAY = 6
private const val FIRST_HOUR_OF_NIGHT = 18

/** By the clock of the device, from six to six, or else by the theme. */
fun isNight(
    byHour: Boolean,
    dark: Boolean,
    hour: Int,
): Boolean = if (byHour) hour < FIRST_HOUR_OF_DAY || hour >= FIRST_HOUR_OF_NIGHT else dark

/** The scene chosen, or each day the next of the list, where a photo takes part only when there is one. */
fun sceneOf(
    choice: Background,
    epochDay: Long,
): String {
    if (!choice.daily) return choice.scene.takeIf { it in SceneLooks } ?: SceneLooks.keys.first()
    val there = SceneLooks.keys.filter { it != "photo" || choice.photo != null }
    return there[Math.floorMod(epochDay, there.size.toLong()).toInt()]
}

/** `#rrggbb` as a colour; nothing when it is not one. */
fun hexColor(written: String): Color? =
    written
        .takeIf { it.length == 7 && it[0] == '#' }
        ?.drop(1)
        ?.toLongOrNull(16)
        ?.let { Color(0xFF000000 or it) }

/** How light a colour is, as the reading of one colour over another counts it (parts from 0 to 255). */
private fun lightness(
    red: Double,
    green: Double,
    blue: Double,
): Double {
    fun linear(part: Double): Double {
        val share = part / 255
        return if (share <= 0.04045) share / 12.92 else ((share + 0.055) / 1.055).pow(2.4)
    }
    return 0.2126 * linear(red) + 0.7152 * linear(green) + 0.0722 * linear(blue)
}

/**
 * The colour of the menu over a photo, as web/src/scene/photo.ts works it out: the middle of its points, darkened until
 * what is written quietest there reads even with white behind the glass of the menu.
 */
fun menuColor(points: IntArray): String {
    var color = listOf(16, 8, 0).map { shift -> points.sumOf { ((it shr shift) and 0xFF).toLong() }.toDouble() / points.size }
    val quiet = PhotoLimits.quiet
    val written = lightness(quiet[0].toDouble(), quiet[1].toDouble(), quiet[2].toDouble())

    fun behind(): Double {
        val (red, green, blue) = color.map { it * (1 - PhotoLimits.THROUGH) + 255 * PhotoLimits.THROUGH }
        return lightness(red, green, blue)
    }
    while ((written + 0.05) / (behind() + 0.05) < 4.5) color = color.map { it * 0.9 }
    return "#" + color.joinToString("") { floor(it).toInt().toString(16).padStart(2, '0') }
}

/** A colour of a fading: its place, and how solid it is. */
@Serializable
class SceneStop(
    val at: Float,
    val c: String,
    val a: Float,
)

/** One thing of a scene: a path, the head of the bot of a flower, or the photo of the person. */
@Serializable
class SceneShape(
    val d: String? = null,
    /** `#rrggbb`, the name of a colour of the design system, or `photo`, that of the menu over the photo. */
    val c: String? = null,
    /** A fading from `from` to `to`. */
    val shade: List<SceneStop>? = null,
    val from: Float = 0f,
    val to: Float = 0f,
    val a: Float = 1f,
    val stroke: Float? = null,
    /** How many times as big, then how far across and down. */
    val t: List<Float>? = null,
    val bot: Int? = null,
    val x: Float = 0f,
    val y: Float = 0f,
    val size: Float = 0f,
    /** Which flower of the garden this is part of: there are only as many as there are bots. */
    val flower: Int? = null,
    val photo: List<Float>? = null,
)

private typealias Frames = Map<String, Map<String, List<SceneShape>>>

@Serializable
class SceneDrawing(
    val shapes: Frames,
    /** The garden of who has no bot: flowers without a face. */
    val bare: Frames? = null,
    /** The photo, once there is one. */
    val given: Frames? = null,
)

@Volatile private var drawings: Map<String, SceneDrawing>? = null

/** Read once, the first time a scene is drawn. Never on the thread of the screen. */
fun sceneDrawings(context: Context): Map<String, SceneDrawing> =
    drawings ?: context.resources
        .openRawResource(R.raw.scenes)
        .use { it.readBytes().decodeToString() }
        .let { Wire.decodeFromString(MapSerializer(String.serializer(), SceneDrawing.serializer()), it) }
        .also { drawings = it }

/** A bot as a flower of the garden. */
data class SceneBot(
    val shape: String,
    val color: String,
    val state: String,
)

/** All that one picture of a scene is made of. Two of the same make the same picture. */
data class ScenePicture(
    val scene: String,
    val night: Boolean,
    val frame: String,
    val width: Int,
    val height: Int,
    val palette: Palette,
    val bots: List<SceneBot> = emptyList(),
    /** The photo of the person and the colour of the menu over it, once both are here. */
    val photo: ImageBitmap? = null,
    val tint: Color = Color.Transparent,
)

/** The shapes of a picture, chosen by what there is to show. */
private fun SceneDrawing.shapesOf(picture: ScenePicture): List<SceneShape> {
    val frames =
        when {
            picture.photo != null && given != null -> given
            picture.bots.isEmpty() && bare != null -> bare
            else -> shapes
        }
    return frames.getValue(if (picture.night) "night" else "day").getValue(picture.frame)
}

/** Fills the picture as the web fills its place: as large as needed, centred, standing on the bottom. */
fun drawScene(
    context: Context,
    picture: ScenePicture,
    frame: SceneFrame,
    look: SceneLook,
): ImageBitmap {
    val made = ImageBitmap(picture.width, picture.height)
    val whole = Size(picture.width.toFloat(), picture.height.toFloat())
    val grown = max(whole.width / frame.width, whole.height / frame.height)
    val shapes = sceneDrawings(context).getValue(picture.scene).shapesOf(picture)
    CanvasDrawScope().draw(Density(1f), LayoutDirection.Ltr, PictureCanvas(made), whole) {
        translate((whole.width - frame.width * grown) / 2, whole.height - frame.height * grown) {
            scale(grown, pivot = Offset.Zero) {
                if (frame.sky) {
                    val sky = Brush.verticalGradient(listOf(look.skyTop, look.skyFoot), 0f, frame.height)
                    drawRect(sky, size = Size(frame.width, frame.height))
                }
                shapes
                    .filter { it.flower == null || it.flower < picture.bots.size || picture.bots.isEmpty() }
                    .forEach { shape(it, picture, grown) }
            }
        }
    }
    return made
}

private fun ScenePicture.ink(written: String): Color = hexColor(written) ?: if (written == "photo") tint else palette.named(written)

private fun DrawScope.shape(
    one: SceneShape,
    picture: ScenePicture,
    grown: Float,
) {
    when {
        one.bot != null -> head(one, picture.bots[one.bot], picture, grown)
        one.photo != null -> picture.photo?.let { cropped(it, one.photo[0], one.photo[1]) }
        one.d != null -> {
            val path = PathParser().parsePathString(one.d).toPath()
            val (times, across, down) = one.t ?: listOf(1f, 0f, 0f)
            withTransform({
                translate(across, down)
                scale(times, times, Offset.Zero)
            }) {
                val shade = one.shade
                val style = one.stroke?.let(::Stroke)
                if (shade != null) {
                    val stops =
                        shade
                            .map { it.at to picture.ink(it.c).copy(alpha = it.a) }
                            .toTypedArray()
                    drawPath(path, Brush.verticalGradient(*stops, startY = one.from, endY = one.to))
                } else {
                    val color = picture.ink(requireNotNull(one.c))
                    if (style == null) drawPath(path, color, one.a) else drawPath(path, color, one.a, style)
                }
            }
        }
    }
}

private fun DrawScope.head(
    one: SceneShape,
    bot: SceneBot,
    picture: ScenePicture,
    grown: Float,
) {
    val px = (one.size * grown).roundToInt().coerceAtLeast(1)
    val face = facePicture(bot.shape, picture.palette.named(bot.color), px, bot.state)
    withTransform({
        translate(one.x, one.y)
        scale(one.size / px, one.size / px, Offset.Zero)
    }) { drawImage(face) }
}

/** The middle of the photo, filling `width` by `height` of the frame. */
private fun DrawScope.cropped(
    photo: ImageBitmap,
    width: Float,
    height: Float,
) {
    val grown = max(width / photo.width, height / photo.height)
    val part = IntSize((width / grown).roundToInt(), (height / grown).roundToInt())
    val from = IntOffset((photo.width - part.width) / 2, (photo.height - part.height) / 2)
    drawImage(photo, from, part, IntOffset.Zero, IntSize(width.roundToInt(), height.roundToInt()))
}
