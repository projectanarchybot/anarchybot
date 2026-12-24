// A bar: how far a number got towards its most.
package anarchy.app.widgets

import android.graphics.Canvas
import android.graphics.RectF
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.core.graphics.createBitmap
import androidx.glance.GlanceModifier
import androidx.glance.Image
import androidx.glance.ImageProvider
import androidx.glance.layout.height
import androidx.glance.layout.width
import android.graphics.Paint as Brush

private const val HIGH = 8

/** Said by the words beside it, never by itself. */
@Composable
fun Bar(
    paint: Paint,
    part: Float,
    color: String,
    width: Dp,
) {
    val wide = paint.pixels(width.value.toInt())
    val high = paint.pixels(HIGH)
    val made = createBitmap(wide, high)
    val canvas = Canvas(made)
    val brush = Brush(Brush.ANTI_ALIAS_FLAG)
    val round = high / 2f

    fun draw(
        to: Float,
        ink: Int,
    ) {
        brush.color = ink
        canvas.drawRoundRect(RectF(0f, 0f, to, high.toFloat()), round, round, brush)
    }
    draw(wide.toFloat(), paint.palette.field.toArgb())
    if (part > 0) draw((wide * part).coerceAtLeast(high.toFloat()), paint.palette.tone(color).toArgb())
    Image(ImageProvider(made), null, GlanceModifier.width(width).height(HIGH.dp))
}
