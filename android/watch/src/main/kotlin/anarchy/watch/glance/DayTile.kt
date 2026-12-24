// "Cartão do dia": what is on today and the way to speak, one swipe from the face.
package anarchy.watch.glance

import anarchy.shared.generated.Art
import anarchy.shared.generated.DarkPalette
import anarchy.shared.generated.Icons
import anarchy.shared.look.iconPicture
import anarchy.shared.look.named
import anarchy.watch.EXTRA_PAGE
import anarchy.watch.MainActivity
import anarchy.watch.data.Row
import anarchy.watch.data.dayRows
import anarchy.watch.data.look
import anarchy.watch.graph
import android.graphics.Bitmap
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.graphics.toArgb
import androidx.concurrent.futures.CallbackToFutureAdapter
import androidx.wear.protolayout.ActionBuilders
import androidx.wear.protolayout.ColorBuilders.argb
import androidx.wear.protolayout.DimensionBuilders.dp
import androidx.wear.protolayout.DimensionBuilders.sp
import androidx.wear.protolayout.LayoutElementBuilders
import androidx.wear.protolayout.ModifiersBuilders
import androidx.wear.protolayout.ResourceBuilders
import androidx.wear.protolayout.TimelineBuilders
import androidx.wear.tiles.RequestBuilders
import androidx.wear.tiles.TileBuilders
import androidx.wear.tiles.TileService
import com.google.common.util.concurrent.ListenableFuture
import java.io.ByteArrayOutputStream
import java.time.Duration
import java.time.LocalDate
import java.time.LocalDateTime

private const val VERSION = "1"
private const val DRAWN = 316f
private const val MOST_ROWS = 2
private const val PICTURE_PX = 68
private const val MIC = "mic"

private val KINDS =
    listOf("appointment", "medicine", "bill", "expense", "parcel", "upkeep", "meal", "contact", "habit", "entry", "task", "reminder")

/** The name a picture goes by in the card: the same icon in the same colour is one picture. */
private fun name(look: Pair<Art, String>) = KINDS.first { look(it).first === look.first }

private fun picture(
    art: Art,
    tone: Color,
): ResourceBuilders.ImageResource {
    val bytes = ByteArrayOutputStream()
    iconPicture(art, tone, PICTURE_PX).asAndroidBitmap().compress(Bitmap.CompressFormat.PNG, 100, bytes)
    val inline =
        ResourceBuilders.InlineImageResource
            .Builder()
            .setData(bytes.toByteArray())
            .setWidthPx(PICTURE_PX)
            .setHeightPx(PICTURE_PX)
            .setFormat(ResourceBuilders.IMAGE_FORMAT_UNDEFINED)
            .build()
    return ResourceBuilders.ImageResource
        .Builder()
        .setInlineResource(inline)
        .build()
}

class DayTile : TileService() {
    override fun onTileRequest(requestParams: RequestBuilders.TileRequest): ListenableFuture<TileBuilders.Tile> =
        CallbackToFutureAdapter.getFuture { completer ->
            val scale = requestParams.deviceConfiguration.screenWidthDp / DRAWN
            completer.set(tile(scale))
            "day"
        }

    override fun onTileResourcesRequest(
        requestParams: RequestBuilders.ResourcesRequest,
    ): ListenableFuture<ResourceBuilders.Resources> =
        CallbackToFutureAdapter.getFuture { completer ->
            val resources = ResourceBuilders.Resources.Builder().setVersion(VERSION)
            KINDS.forEach {
                val (icon, tone) = look(it)
                resources.addIdToImageMapping(it, picture(icon, DarkPalette.named(tone)))
            }
            resources.addIdToImageMapping(MIC, picture(Icons.mic, Color.White))
            completer.set(resources.build())
            "pictures"
        }

    private fun tile(scale: Float): TileBuilders.Tile {
        val words = graph.words()
        val rows = if (graph.session == null) emptyList() else dayRows(graph.day.items, graph.day.events, words).take(MOST_ROWS)
        val column = LayoutElementBuilders.Column.Builder()
        column.addContent(text(words.app_watch_label_day, 15f * scale, DarkPalette.ink, bold = true))
        if (rows.isEmpty()) column.addContent(text(words.app_watch_nothingToday, 13f * scale, DarkPalette.muted))
        rows.forEach {
            column.addContent(gap(8f * scale))
            column.addContent(row(it, scale))
        }
        column.addContent(gap(8f * scale))
        column.addContent(pill(words.app_watch_talk, scale))
        // Another day, other things: read again from what is kept at midnight, and not before.
        val tomorrow = Duration.between(LocalDateTime.now(), LocalDate.now().plusDays(1).atStartOfDay())
        return TileBuilders.Tile
            .Builder()
            .setResourcesVersion(VERSION)
            .setFreshnessIntervalMillis(tomorrow.toMillis())
            .setTileTimeline(TimelineBuilders.Timeline.fromLayoutElement(column.build()))
            .build()
    }

    private fun text(
        words: String,
        size: Float,
        color: Color,
        bold: Boolean = false,
    ): LayoutElementBuilders.Text {
        val style =
            LayoutElementBuilders.FontStyle
                .Builder()
                .setSize(sp(size))
                .setColor(argb(color.toArgb()))
        if (bold) style.setWeight(LayoutElementBuilders.FONT_WEIGHT_BOLD)
        return LayoutElementBuilders.Text
            .Builder()
            .setText(words)
            .setFontStyle(style.build())
            .setMaxLines(1)
            .build()
    }

    private fun gap(height: Float) =
        LayoutElementBuilders.Spacer
            .Builder()
            .setHeight(dp(height))
            .build()

    private fun space(width: Float) =
        LayoutElementBuilders.Spacer
            .Builder()
            .setWidth(dp(width))
            .build()

    private fun image(
        id: String,
        size: Float,
    ) = LayoutElementBuilders.Image
        .Builder()
        .setResourceId(id)
        .setWidth(dp(size))
        .setHeight(dp(size))
        .build()

    /** A rounded shape that opens `page` of the app. */
    private fun shape(
        page: String,
        color: Color,
        radius: Float,
    ): ModifiersBuilders.Modifiers {
        val activity =
            ActionBuilders.AndroidActivity
                .Builder()
                .setPackageName(packageName)
                .setClassName(MainActivity::class.java.name)
                .addKeyToExtraMapping(
                    EXTRA_PAGE,
                    ActionBuilders.AndroidStringExtra
                        .Builder()
                        .setValue(page)
                        .build(),
                ).build()
        val corner =
            ModifiersBuilders.Corner
                .Builder()
                .setRadius(dp(radius))
                .build()
        return ModifiersBuilders.Modifiers
            .Builder()
            .setBackground(
                ModifiersBuilders.Background
                    .Builder()
                    .setColor(argb(color.toArgb()))
                    .setCorner(corner)
                    .build(),
            ).setClickable(
                ModifiersBuilders.Clickable
                    .Builder()
                    .setId(page)
                    .setOnClick(
                        ActionBuilders.LaunchAction
                            .Builder()
                            .setAndroidActivity(activity)
                            .build(),
                    ).build(),
            ).build()
    }

    private fun row(
        row: Row,
        scale: Float,
    ): LayoutElementBuilders.Box {
        val words = LayoutElementBuilders.Column.Builder().setHorizontalAlignment(LayoutElementBuilders.HORIZONTAL_ALIGN_START)
        words.addContent(text(row.title, 15f * scale, DarkPalette.ink, bold = true))
        row.sub?.let { words.addContent(text(it, 12f * scale, DarkPalette.muted)) }
        val content =
            LayoutElementBuilders.Row
                .Builder()
                .addContent(space(12f * scale))
                .addContent(image(name(row.look), 34f * scale))
                .addContent(space(10f * scale))
                .addContent(words.build())
                .build()
        return LayoutElementBuilders.Box
            .Builder()
            .setWidth(dp(236f * scale))
            .setHeight(dp(56f * scale))
            .setHorizontalAlignment(LayoutElementBuilders.HORIZONTAL_ALIGN_START)
            .setModifiers(shape("today", DarkPalette.field, 28f * scale))
            .addContent(content)
            .build()
    }

    private fun pill(
        label: String,
        scale: Float,
    ): LayoutElementBuilders.Box {
        val content =
            LayoutElementBuilders.Row
                .Builder()
                .addContent(image(MIC, 17f * scale))
                .addContent(space(7f * scale))
                .addContent(text(label, 15f * scale, Color.White, bold = true))
                .build()
        return LayoutElementBuilders.Box
            .Builder()
            .setWidth(dp(116f * scale))
            .setHeight(dp(48f * scale))
            .setModifiers(shape("talk", DarkPalette.blue, 24f * scale))
            .addContent(content)
            .build()
    }
}
