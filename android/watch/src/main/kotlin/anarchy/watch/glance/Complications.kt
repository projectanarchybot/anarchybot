// The three complications of the face: the next appointment, the requests waiting and the main bot,
// which a touch speaks to.
package anarchy.watch.glance

import anarchy.shared.generated.DarkPalette
import anarchy.shared.generated.Icons
import anarchy.shared.look.facePicture
import anarchy.shared.look.iconPicture
import anarchy.shared.look.named
import anarchy.watch.EXTRA_PAGE
import anarchy.watch.MainActivity
import anarchy.watch.assistant
import anarchy.watch.data.Coming
import anarchy.watch.data.appointments
import anarchy.watch.data.time
import anarchy.watch.graph
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.graphics.drawable.Icon
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.wear.watchface.complications.data.ComplicationData
import androidx.wear.watchface.complications.data.ComplicationType
import androidx.wear.watchface.complications.data.LongTextComplicationData
import androidx.wear.watchface.complications.data.MonochromaticImage
import androidx.wear.watchface.complications.data.PlainComplicationText
import androidx.wear.watchface.complications.data.ShortTextComplicationData
import androidx.wear.watchface.complications.data.SmallImage
import androidx.wear.watchface.complications.data.SmallImageComplicationData
import androidx.wear.watchface.complications.data.SmallImageType
import androidx.wear.watchface.complications.datasource.ComplicationDataTimeline
import androidx.wear.watchface.complications.datasource.ComplicationRequest
import androidx.wear.watchface.complications.datasource.SuspendingComplicationDataSourceService
import androidx.wear.watchface.complications.datasource.SuspendingTimelineComplicationDataSourceService
import androidx.wear.watchface.complications.datasource.TimeInterval
import androidx.wear.watchface.complications.datasource.TimelineEntry
import java.time.Instant

private const val PICTURE_PX = 96

private fun text(words: String) = PlainComplicationText.Builder(words).build()

private fun Context.opens(page: String): PendingIntent =
    PendingIntent.getActivity(
        this,
        page.hashCode(),
        Intent(this, MainActivity::class.java)
            .putExtra(EXTRA_PAGE, page)
            .addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_SINGLE_TOP),
        PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
    )

private fun calendar() =
    MonochromaticImage.Builder(Icon.createWithBitmap(iconPicture(Icons.calendar, Color.White, PICTURE_PX).asAndroidBitmap())).build()

/** The title and hour of an appointment, or only the calendar when there is none left. */
private fun Context.next(
    type: ComplicationType,
    coming: Coming?,
): ComplicationData? {
    val words = graph.words()
    val at = coming?.at?.let(::time)
    val said = coming?.let { listOfNotNull(it.title, at).joinToString(" · ") } ?: words.app_watch_nothingToday
    return when (type) {
        ComplicationType.SHORT_TEXT ->
            ShortTextComplicationData
                .Builder(text(at ?: "—"), text(said))
                .setMonochromaticImage(calendar())
                .setTapAction(opens("today"))
                .build()
        ComplicationType.LONG_TEXT ->
            LongTextComplicationData
                .Builder(text(said), text(said))
                .setMonochromaticImage(calendar())
                .setTapAction(opens("today"))
                .build()
        else -> null
    }
}

class Next : SuspendingTimelineComplicationDataSourceService() {
    override suspend fun onComplicationRequest(request: ComplicationRequest): ComplicationDataTimeline? {
        val now = Instant.now()
        val coming =
            appointments(graph.day.items, graph.day.events).filter { it.at != null && it.at > now.toEpochMilli() }
        val none = next(request.complicationType, null) ?: return null
        var from = now.minusSeconds(1)
        // Each one until it begins, when the face turns to the next by itself.
        val entries =
            coming.mapNotNull { one ->
                val until = Instant.ofEpochMilli(requireNotNull(one.at))
                val shown = next(request.complicationType, one) ?: return@mapNotNull null
                TimelineEntry(TimeInterval(from, until), shown).also { from = until }
            }
        return ComplicationDataTimeline(none, entries)
    }

    override fun getPreviewData(type: ComplicationType): ComplicationData? =
        next(type, Coming(graph.words().app_watch_label_next, null, System.currentTimeMillis(), null))
}

private fun Context.waiting(
    type: ComplicationType,
    count: Int,
): ComplicationData? {
    if (type != ComplicationType.SHORT_TEXT) return null
    val words = graph.words()
    return ShortTextComplicationData
        .Builder(text(count.toString()), text("${words.app_watch_label_waiting}: $count"))
        .setTapAction(opens("home"))
        .build()
}

class Waiting : SuspendingComplicationDataSourceService() {
    override suspend fun onComplicationRequest(request: ComplicationRequest) = waiting(request.complicationType, Glances.waiting(this))

    override fun getPreviewData(type: ComplicationType) = waiting(type, 1)
}

private fun Context.talk(type: ComplicationType): ComplicationData? {
    if (type != ComplicationType.SMALL_IMAGE) return null
    val state = graph.session?.state?.value
    val bot = assistant(state)?.let { state?.agent(it) }
    val picture =
        if (bot == null) {
            iconPicture(Icons.mic, DarkPalette.violet, PICTURE_PX)
        } else {
            facePicture(bot.shape, DarkPalette.named(bot.color), PICTURE_PX)
        }
    val image = SmallImage.Builder(Icon.createWithBitmap(picture.asAndroidBitmap()), SmallImageType.PHOTO).build()
    return SmallImageComplicationData
        .Builder(image, text(graph.words().app_watch_label_talk))
        .setTapAction(opens("talk"))
        .build()
}

class Talk : SuspendingComplicationDataSourceService() {
    override suspend fun onComplicationRequest(request: ComplicationRequest) = talk(request.complicationType)

    override fun getPreviewData(type: ComplicationType) = talk(type)
}
