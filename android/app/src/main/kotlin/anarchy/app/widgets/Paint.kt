// What a widget is drawn with: the colours of the theme chosen in the app, its pictures and where
// each touch leads.
package anarchy.app.widgets

import anarchy.app.EXTRA_PLACE
import anarchy.app.MainActivity
import anarchy.app.call.DialActivity
import anarchy.shared.generated.Art
import anarchy.shared.generated.DarkPalette
import anarchy.shared.generated.LightPalette
import anarchy.shared.generated.Palette
import anarchy.shared.generated.Words
import anarchy.shared.glance.Face
import anarchy.shared.glance.Tap
import anarchy.shared.look.facePicture
import anarchy.shared.look.iconPicture
import anarchy.shared.look.markPicture
import anarchy.shared.look.named
import android.content.Context
import android.content.Intent
import android.content.res.Configuration
import android.graphics.Bitmap
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.glance.action.Action
import androidx.glance.appwidget.action.actionSendBroadcast
import androidx.glance.appwidget.action.actionStartActivity
import androidx.glance.unit.ColorProvider
import kotlin.math.roundToInt
import androidx.glance.color.ColorProvider as DayNight
import androidx.glance.unit.ColorProvider as OneColor

/** The colour something goes by in a scene. */
internal fun Palette.tone(name: String): Color =
    when (name) {
        "muted" -> muted
        "field" -> field
        "greenInk" -> greenInk
        "orangeInk" -> orangeInk
        "orangeSoft" -> orangeSoft
        else -> named(name)
    }

class Paint(
    val context: Context,
    val words: Words,
    theme: String,
    private val appWidgetId: Int,
    private val server: String,
    private val person: String,
) {
    private val system = theme != "light" && theme != "dark"
    private val night =
        theme == "dark" ||
            (system && context.resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK == Configuration.UI_MODE_NIGHT_YES)

    /** Of now, for the pictures, which have one colour each. */
    val palette = if (night) DarkPalette else LightPalette

    fun color(pick: Palette.() -> Color): ColorProvider =
        if (system) DayNight(day = LightPalette.pick(), night = DarkPalette.pick()) else OneColor(palette.pick())

    fun color(name: String): ColorProvider = color { tone(name) }

    fun pixels(dp: Int): Int = (dp * context.resources.displayMetrics.density).roundToInt()

    fun face(
        face: Face,
        size: Int,
    ): Bitmap = facePicture(face.shape, palette.named(face.color), pixels(size), face.state).asAndroidBitmap()

    /** `color` of nothing draws it whole in white, to be tinted by whoever shows it. */
    fun icon(
        art: Art,
        size: Int,
        color: String? = null,
    ): Bitmap = iconPicture(art, color?.let { palette.tone(it) } ?: Color.White, pixels(size), lit = color != null).asAndroidBitmap()

    fun mark(size: Int): Bitmap = markPicture(palette.ink, { palette.named(it) }, pixels(size)).asAndroidBitmap()

    fun action(tap: Tap): Action =
        when (tap) {
            is Tap.Open -> {
                actionStartActivity(
                    Intent(context, MainActivity::class.java)
                        .putExtra(EXTRA_PLACE, tap.place)
                        .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_SINGLE_TOP),
                )
            }

            is Tap.Call -> {
                actionStartActivity(DialActivity.intent(context, tap.bot))
            }

            Tap.Choose -> {
                actionStartActivity(ConfigureActivity.intent(context, appWidgetId))
            }

            is Tap.Hear -> {
                actionSendBroadcast(ActionReceiver.hear(context, server, person, tap.piece))
            }

            is Tap.Do -> {
                actionSendBroadcast(ActionReceiver.intent(context, server, person, tap.act))
            }
        }
}
