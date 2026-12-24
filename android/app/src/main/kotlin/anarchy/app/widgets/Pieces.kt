// The pieces the widgets are made of, with the sizes of the approved drawings.
package anarchy.app.widgets

import anarchy.app.R
import anarchy.shared.generated.Art
import anarchy.shared.generated.Icons
import anarchy.shared.glance.Check
import anarchy.shared.glance.Face
import anarchy.shared.glance.Key
import anarchy.shared.glance.Tap
import android.graphics.Bitmap
import androidx.compose.runtime.Composable
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.glance.ColorFilter
import androidx.glance.GlanceModifier
import androidx.glance.Image
import androidx.glance.ImageProvider
import androidx.glance.LocalContext
import androidx.glance.action.clickable
import androidx.glance.background
import androidx.glance.layout.Alignment
import androidx.glance.layout.Box
import androidx.glance.layout.Column
import androidx.glance.layout.ContentScale
import androidx.glance.layout.Row
import androidx.glance.layout.Spacer
import androidx.glance.layout.fillMaxSize
import androidx.glance.layout.fillMaxWidth
import androidx.glance.layout.height
import androidx.glance.layout.padding
import androidx.glance.layout.size
import androidx.glance.layout.width
import androidx.glance.semantics.contentDescription
import androidx.glance.semantics.semantics
import androidx.glance.unit.ColorProvider

internal const val PADDING = 16

/** Of what is one line high. */
internal const val LOW_PADDING = 10

/** The height of a button. */
internal const val PRESS = 44

fun GlanceModifier.shape(
    drawable: Int,
    color: ColorProvider,
) = background(ImageProvider(drawable), ContentScale.FillBounds, ColorFilter.tint(color))

/** Said by TalkBack in the place of its pictures. */
fun GlanceModifier.said(words: String) = semantics { contentDescription = words }

/**
 * A line around the card colour. One shape over another: a shape of only a line comes out filled
 * once the widget tints it.
 */
@Composable
fun Outlined(
    paint: Paint,
    outer: Int,
    inner: Int,
    line: ColorProvider,
    width: Int,
    modifier: GlanceModifier,
    content: @Composable () -> Unit = {},
) = Box(modifier.shape(outer, line).padding(width.dp)) {
    Box(GlanceModifier.fillMaxSize().shape(inner, paint.color { card }), Alignment.Center) { content() }
}

@Composable
fun Say(
    paint: Paint,
    text: String,
    type: Type,
    width: Dp,
    color: ColorProvider = paint.color { ink },
    lines: Int = 1,
) {
    if (text.isEmpty()) return
    val context = LocalContext.current
    val drawn = inked(context, text, type, paint.pixels(width.value.toInt()), lines)
    val density = context.resources.displayMetrics.density
    Image(
        ImageProvider(drawn),
        contentDescription = text,
        modifier = GlanceModifier.size((drawn.width / density).dp, (drawn.height / density).dp),
        colorFilter = ColorFilter.tint(color),
    )
}

@Composable
fun Picture(
    bitmap: Bitmap,
    size: Int,
    modifier: GlanceModifier = GlanceModifier,
    words: String? = null,
    tint: ColorProvider? = null,
) = Image(ImageProvider(bitmap), words, modifier.size(size.dp), colorFilter = tint?.let { ColorFilter.tint(it) })

@Composable
fun FaceOf(
    paint: Paint,
    face: Face,
    size: Int,
    name: String? = null,
) = Picture(paint.face(face, size), size, words = name)

@Composable
fun IconOf(
    paint: Paint,
    art: Art,
    size: Int,
    color: String,
) = Picture(paint.icon(art, size, color), size)

@Composable
fun Gap(size: Int) = Spacer(GlanceModifier.size(size.dp))

/** A round button with only a drawing on it. */
@Composable
fun Disc(
    paint: Paint,
    art: Art,
    fill: ColorProvider,
    ink: ColorProvider,
    words: String,
    tap: Tap?,
    size: Int = 44,
) {
    val base = GlanceModifier.size(size.dp).shape(R.drawable.widget_oval, fill).said(words)
    Box(if (tap == null) base else base.clickable(paint.action(tap)), Alignment.Center) {
        Picture(paint.icon(art, size / 2), size / 2, tint = ink)
    }
}

@Composable
fun Press(
    paint: Paint,
    key: Key,
    width: Dp,
    modifier: GlanceModifier = GlanceModifier,
) {
    val fill = if (key.strong) paint.color { strong } else paint.color { field }
    val ink = if (key.strong) paint.color { onStrong } else paint.color { ink }
    Box(
        modifier
            .width(width)
            .height(PRESS.dp)
            .shape(R.drawable.widget_round_22, fill)
            .clickable(paint.action(key.tap))
            .said(key.label),
        Alignment.Center,
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            key.art?.let {
                Picture(paint.icon(it, 18), 18, tint = ink)
                Gap(8)
            }
            Say(paint, key.label, Type.Button, width - if (key.art == null) 24.dp else 50.dp, ink)
        }
    }
}

/** Buttons side by side, each with the same width. */
@Composable
fun Presses(
    paint: Paint,
    keys: List<Key>,
    width: Dp,
) {
    val each = (width - 8.dp * (keys.size - 1)) / keys.size.coerceAtLeast(1)
    Row(GlanceModifier.fillMaxWidth()) {
        keys.forEachIndexed { at, key ->
            if (at > 0) Gap(8)
            Press(paint, key, each)
        }
    }
}

/** A line with its mark, which a touch sets or takes back. */
@Composable
fun CheckRow(
    paint: Paint,
    check: Check,
    width: Dp,
) {
    val said = listOf(check.title, check.end).filter { it.isNotEmpty() }.joinToString(", ")
    val state = if (check.done) paint.words.app_checked else paint.words.app_unchecked
    val base = GlanceModifier.fillMaxWidth().height(44.dp).said("$said, $state")
    val touched = check.tap?.let { base.clickable(paint.action(it)) } ?: base
    Row(touched, verticalAlignment = Alignment.CenterVertically) {
        if (check.done) {
            Box(GlanceModifier.size(24.dp).shape(R.drawable.widget_oval, paint.color { green }), Alignment.Center) {
                Picture(paint.icon(Icons.check, 14), 14, tint = paint.color { card })
            }
        } else {
            val round = R.drawable.widget_oval
            Outlined(paint, round, round, paint.color { outline }, 2, GlanceModifier.size(24.dp))
        }
        Gap(10)
        Column(GlanceModifier.defaultWeight()) {
            Say(paint, check.title, Type.Body, width - 90.dp, paint.color(if (check.done) "muted" else "ink"))
        }
        Say(paint, check.end, Type.Note, 72.dp, paint.color { muted })
    }
}

/** The card every widget is: a touch anywhere else than a button leads to `tap`. */
@Composable
fun Surface(
    paint: Paint,
    tap: Tap,
    words: String,
    since: String? = null,
    marked: Boolean = false,
    padding: Int = PADDING,
    content: @Composable () -> Unit,
) {
    Box(GlanceModifier.fillMaxSize().clickable(paint.action(tap)).said(words)) {
        val inner = if (marked) R.drawable.widget_round_24 else R.drawable.widget_round_25
        val line = if (marked) paint.color { orange } else paint.color { line }
        val edge = if (marked) 2 else 1
        Outlined(paint, R.drawable.widget_round_26, inner, line, edge, GlanceModifier.fillMaxSize()) {
            Column(GlanceModifier.fillMaxSize().padding((padding - edge).dp)) {
                Column(GlanceModifier.fillMaxWidth().defaultWeight()) { content() }
                since?.let { Say(paint, it, Type.Small, 200.dp, paint.color { muted }) }
            }
        }
    }
}
