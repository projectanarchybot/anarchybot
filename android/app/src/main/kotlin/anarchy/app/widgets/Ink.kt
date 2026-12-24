// Text drawn as a picture: what the system draws in a widget cannot use the letters of the app.
package anarchy.app.widgets

import anarchy.shared.R
import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.text.Layout
import android.text.StaticLayout
import android.text.TextPaint
import android.text.TextUtils
import android.util.TypedValue
import androidx.core.graphics.createBitmap
import kotlin.math.ceil

/** Size and height of a line in sp, and weight. */
class Type(
    val size: Float,
    val line: Float,
    val weight: Int = 400,
) {
    companion object {
        val Small = Type(12f, 16f, 500)
        val Note = Type(13f, 18f)
        val Label = Type(13f, 18f, 500)
        val Body = Type(15f, 21f)
        val Strong = Type(15f, 21f, 600)
        val Button = Type(14f, 20f, 600)
        val Title = Type(17f, 23f, 600)
        val Value = Type(20f, 26f, 600)
        val Head = Type(22f, 28f, 600)
    }
}

/** Titles sit closer, as on the web. */
private const val TITLE_FROM = 20f
private const val TITLE_SPACING = -0.02f

/** Of the room, since letters do not get smaller exactly in proportion. */
private const val FITTING = 0.96f

/**
 * White letters on nothing, to be tinted, no wider than `most` pixels. Letters made larger by the
 * system get smaller again, down to their own size, rather than cut a line or a word.
 */
fun inked(
    context: Context,
    text: String,
    type: Type,
    most: Int,
    lines: Int,
): Bitmap {
    val metrics = context.resources.displayMetrics
    val paint =
        TextPaint(TextPaint.ANTI_ALIAS_FLAG).apply {
            typeface = context.resources.getFont(R.font.geist)
            fontVariationSettings = "'wght' ${type.weight}"
            fontFeatureSettings = "tnum"
            textSize = TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_SP, type.size, metrics)
            letterSpacing = if (type.size >= TITLE_FROM) TITLE_SPACING else 0f
        }
    val asked = paint.textSize
    val own = TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_DIP, type.size, metrics)
    val whole = if (lines == 1) listOf(text) else text.split(' ')
    val longest = whole.maxOf { Layout.getDesiredWidth(it, paint) }
    if (longest > most && asked > own) paint.textSize = (asked * most * FITTING / longest).coerceAtLeast(own)
    val height = TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_SP, type.line, metrics) * paint.textSize / asked
    val natural = paint.fontMetrics.let { it.descent - it.ascent }
    val width = ceil(Layout.getDesiredWidth(text, paint)).toInt().coerceIn(1, most.coerceAtLeast(1))
    val layout =
        StaticLayout.Builder
            .obtain(text, 0, text.length, paint, width)
            .setMaxLines(lines)
            .setEllipsize(TextUtils.TruncateAt.END)
            .setIncludePad(false)
            .setLineSpacing(height - natural, 1f)
            .build()
    val made = createBitmap(width, layout.height.coerceAtLeast(1), Bitmap.Config.ALPHA_8)
    layout.draw(Canvas(made))
    return made
}
