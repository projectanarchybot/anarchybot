// The ring of a habit: how much of the week is done.
package anarchy.app.widgets

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.RectF
import androidx.compose.ui.graphics.toArgb
import androidx.core.graphics.createBitmap
import android.graphics.Paint as Brush

private const val TURN = 360f
private const val TOP = -90f

fun ring(
    paint: Paint,
    done: Int,
    of: Int,
    size: Int,
    stroke: Int,
): Bitmap {
    val side = paint.pixels(size)
    val wide = paint.pixels(stroke).toFloat()
    val made = createBitmap(side, side)
    val canvas = Canvas(made)
    val bounds = RectF(wide / 2, wide / 2, side - wide / 2, side - wide / 2)
    val brush =
        Brush(Brush.ANTI_ALIAS_FLAG).apply {
            style = Brush.Style.STROKE
            strokeWidth = wide
            strokeCap = Brush.Cap.ROUND
            color = paint.palette.field.toArgb()
        }
    canvas.drawArc(bounds, 0f, TURN, false, brush)
    brush.color = paint.palette.blue.toArgb()
    canvas.drawArc(bounds, TOP, TURN * done.coerceAtMost(of) / of.coerceAtLeast(1), false, brush)
    return made
}
