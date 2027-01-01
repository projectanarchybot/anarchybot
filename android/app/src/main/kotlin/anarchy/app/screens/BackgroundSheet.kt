// The window where the background of the screen of conversations is chosen (web/src/scene/Chooser.svelte), and the
// photo of the person made ready before it leaves the device (web/src/scene/photo.ts).
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.IconButton
import anarchy.app.ui.Look
import anarchy.app.ui.Say
import anarchy.app.ui.Segmented
import anarchy.app.ui.Sheet
import anarchy.app.ui.Switch
import anarchy.app.ui.Title
import anarchy.shared.contract.Background
import anarchy.shared.contract.BackgroundCommands
import anarchy.shared.contract.KeptPhoto
import anarchy.shared.contract.Wire
import anarchy.shared.generated.DarkPalette
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.generated.PhotoLimits
import anarchy.shared.generated.SceneLooks
import anarchy.shared.generated.SceneStart
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.SceneBot
import anarchy.shared.look.isNight
import anarchy.shared.look.menuColor
import anarchy.shared.look.pageWords
import anarchy.shared.state.TeamState
import android.content.Context
import android.graphics.Bitmap
import android.graphics.ColorSpace
import android.graphics.ImageDecoder
import android.net.Uri
import android.os.Build
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.core.graphics.scale
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.ByteArrayOutputStream
import java.time.LocalDateTime
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

private val WAYS = listOf("top", "menu", "home")
private val TILE_HEIGHT = 92.dp
private val MANY_COLUMNS = 600.dp
private const val SIZES = 2
private val QUALITIES = listOf(80, 60, 40)
private const val COLOR_SIDE = 32
private const val LARGE_LETTERS = 1.3f

/** The line of Ajustes that says which background is on, and the way to change it. */
@Composable
fun BackgroundChoice(
    activity: MainActivity,
    state: TeamState,
) {
    val words = pageWords()
    val chosen = state.background()
    var open by rememberSaveable { mutableStateOf(false) }
    val named =
        if (chosen.plain) {
            words.background_none
        } else {
            val scene = if (chosen.daily) words.background_daily else words.background_scenes[chosen.scene].orEmpty()
            "$scene · ${words.background_ways[chosen.way].orEmpty()}"
        }
    Say(words.background_title, size = LetterSizes.s13, color = LocalColors.current.muted)
    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
        Say(named, Modifier.weight(1f))
        val says = Modifier.semantics { contentDescription = words.background_changeNamed }
        Button(words.background_change, { open = true }, says, height = 44.dp)
    }
    if (open) BackgroundSheet(activity, state) { open = false }
}

/** A photo of the person made ready to be kept: what goes to the server, the colour of its menu and how it looks. */
internal class Prepared(
    val bytes: ByteArray,
    val color: String,
    val picture: ImageBitmap,
)

@Composable
private fun BackgroundSheet(
    activity: MainActivity,
    state: TeamState,
    close: () -> Unit,
) {
    val w = LocalWords.current
    val words = pageWords()
    val colors = LocalColors.current
    val context = LocalContext.current.applicationContext
    val scope = rememberCoroutineScope()
    var written by rememberSaveable { mutableStateOf(Wire.encodeToString(Background.serializer(), state.background())) }
    val choice = remember(written) { Wire.decodeFromString(Background.serializer(), written) }

    fun change(over: Background) {
        written = Wire.encodeToString(Background.serializer(), over)
    }

    var made by remember { mutableStateOf<Prepared?>(null) }
    var removed by rememberSaveable { mutableStateOf(false) }
    var preparing by remember { mutableStateOf(false) }
    var saving by remember { mutableStateOf(false) }
    var failure by remember { mutableStateOf("") }
    val kept = state.background().photo?.takeIf { !removed }
    val session = activity.graph.session
    val keptPicture by produceState<ImageBitmap?>(null, kept?.taken, session) {
        value = if (kept == null || session == null) null else photoKept(context, session, kept.taken)
    }
    val picture = made?.picture ?: keptPicture.takeIf { kept != null }
    val has = made != null || kept != null
    val unfinished = !choice.plain && !choice.daily && choice.scene == "photo" && !has

    val picker =
        rememberLauncherForActivityResult(ActivityResultContracts.PickVisualMedia()) { uri ->
            if (uri != null) {
                preparing = true
                failure = ""
                scope.launch {
                    val ready = withContext(Dispatchers.IO) { prepared(context, uri) }
                    preparing = false
                    if (ready == null) {
                        failure = w.app_photoFailed
                    } else {
                        made = ready
                        removed = false
                        change(choice.copy(scene = "photo", daily = false, plain = false))
                    }
                }
            }
        }

    fun pickPhoto() = picker.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly))

    fun failed() {
        failure = words.background_saveFailed
        saving = false
    }

    fun save() {
        saving = true
        failure = ""
        scope.launch {
            val photo = made
            if (session == null || (photo != null && !session.keepBackground(photo.bytes, photo.color))) return@launch failed()

            fun choose() = session.askOnce(BackgroundCommands.set(choice)) { reply -> if (reply.error == null) close() else failed() }
            if (removed && photo == null) {
                session.askOnce(BackgroundCommands.removePhoto()) { reply -> if (reply.error == null) choose() else failed() }
            } else {
                choose()
            }
        }
    }

    val dark = colors === DarkPalette
    val night = isNight(choice.hour, dark, LocalDateTime.now().hour)
    val large = LocalDensity.current.fontScale > LARGE_LETTERS
    val width =
        with(LocalDensity.current) {
            LocalWindowInfo.current.containerSize.width
                .toDp()
        }
    Sheet(words.background_title, close, titled = false) {
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
            Title(words.background_title, Modifier.weight(1f), LetterSizes.s20)
            IconButton(Icons.x, w.close, close, ring = colors.line, size = 44.dp)
        }
        Segmented(
            words.background_where,
            WAYS.map { it to words.background_ways[it].orEmpty() },
            choice.way,
            { change(choice.copy(way = it)) },
            columns = if (large) 1 else WAYS.size,
        )
        Column(
            Modifier.fillMaxWidth().selectableGroup().semantics { contentDescription = words.background_scene },
            Arrangement.spacedBy(16.dp),
        ) {
            val columns = if (width >= MANY_COLUMNS) 4 else 2
            SceneLooks.keys.chunked(columns).forEach { line ->
                Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp)) {
                    line.forEach { scene ->
                        val photo = picture.takeIf { scene == "photo" }
                        // The colour of the photo not yet kept is that of its own tile.
                        val shown = made?.let { choice.copy(photo = KeptPhoto(it.color, 0)) } ?: choice
                        Tile(
                            Ground(shown, scene, night, dark, photo, colors),
                            words.background_scenes[scene].orEmpty(),
                            on = choice.scene == scene,
                            flowers = flowers(state, scene),
                            Modifier.weight(1f),
                        ) {
                            change(choice.copy(scene = scene, daily = false, plain = false))
                            if (scene == "photo" && !has) pickPhoto()
                        }
                    }
                    repeat(columns - line.size) { Spacer(Modifier.weight(1f)) }
                }
            }
        }
        if (has || choice.scene == "photo") {
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
                Button(if (has) words.background_changePhoto else words.background_choosePhoto, ::pickPhoto)
                if (has) {
                    Button(
                        words.background_removePhoto,
                        {
                            made = null
                            removed = true
                            if (choice.scene == "photo") change(choice.copy(scene = SceneStart.SCENE))
                        },
                        look = Look.Quiet,
                    )
                }
            }
        }
        if (preparing) {
            Say(words.background_preparing, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, LetterSizes.s13, colors.muted)
        }
        Failure(failure)
        Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(4.dp)) {
            Switch(words.background_hour, choice.hour, words.background_hourHelp) { change(choice.copy(hour = it)) }
            Switch(words.background_daily, choice.daily, words.background_dailyHelp) { change(choice.copy(daily = it, plain = false)) }
            Switch(words.background_none, choice.plain, words.background_noneHelp) { change(choice.copy(plain = it)) }
        }
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp, Alignment.End)) {
            Button(w.cancel, close, look = Look.Quiet)
            Button(w.form_save, ::save, Modifier.testTag("saveBackground"), Look.Strong, enabled = !saving && !preparing && !unfinished)
        }
    }
}

/** One scene to choose, as it looks now. */
@Composable
private fun Tile(
    ground: Ground,
    name: String,
    on: Boolean,
    flowers: List<SceneBot>,
    modifier: Modifier,
    pick: () -> Unit,
) {
    val colors = LocalColors.current
    val shape = RoundedCornerShape(18.dp)
    Column(
        modifier.selectable(on, role = Role.RadioButton, onClick = pick),
        Arrangement.spacedBy(8.dp),
    ) {
        BoxWithConstraints(
            Modifier
                .fillMaxWidth()
                .height(TILE_HEIGHT)
                .clip(shape)
                .background(ground.menu),
        ) {
            scenePicture(ground, "tile", maxWidth, TILE_HEIGHT, colors, flowers)?.let {
                Image(it, null, Modifier.fillMaxSize(), contentScale = ContentScale.FillBounds)
            }
            Box(Modifier.fillMaxSize().border(if (on) 3.dp else 1.dp, if (on) colors.blue else colors.line, shape))
            if (on) {
                Box(
                    Modifier
                        .align(Alignment.TopEnd)
                        .padding(8.dp)
                        .size(24.dp)
                        .background(colors.blue, CircleShape),
                    Alignment.Center,
                ) {
                    Icon(Icons.check, Color.White, size = 14.dp)
                }
            }
        }
        Say(name, size = LetterSizes.s13, weight = if (on) FontWeight.SemiBold else FontWeight.Medium, lines = 2)
    }
}

/**
 * The photo made small, upright and in the common colours, written again from its points so that nothing of where or
 * when it was taken goes with it. Nothing when it cannot be opened or made small enough.
 */
internal fun prepared(
    context: Context,
    uri: Uri,
): Prepared? =
    runCatching {
        val source = ImageDecoder.createSource(context.contentResolver, uri)
        val bitmap =
            ImageDecoder.decodeBitmap(source) { decoder, info, _ ->
                val shrink = min(1f, PhotoLimits.LONGEST / max(info.size.width, info.size.height).toFloat())
                decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
                decoder.setTargetColorSpace(ColorSpace.get(ColorSpace.Named.SRGB))
                decoder.setTargetSize(
                    max(1, (info.size.width * shrink).roundToInt()),
                    max(1, (info.size.height * shrink).roundToInt()),
                )
            }
        val bytes = written(bitmap) ?: return null
        val points = IntArray(COLOR_SIDE * COLOR_SIDE)
        bitmap.scale(COLOR_SIDE, COLOR_SIDE).getPixels(points, 0, COLOR_SIDE, 0, 0, COLOR_SIDE, COLOR_SIDE)
        Prepared(bytes, menuColor(points), bitmap.asImageBitmap())
    }.getOrNull()

/** As WebP within what the server takes, trying smaller and rougher until it fits. */
private fun written(bitmap: Bitmap): ByteArray? {
    @Suppress("DEPRECATION")
    val format = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) Bitmap.CompressFormat.WEBP_LOSSY else Bitmap.CompressFormat.WEBP
    for (step in 0 until SIZES) {
        val small = if (step == 0) bitmap else bitmap.scale(max(1, bitmap.width shr step), max(1, bitmap.height shr step))
        for (quality in QUALITIES) {
            val out = ByteArrayOutputStream()
            if (small.compress(format, quality, out) && out.size() <= PhotoLimits.MOST) return out.toByteArray()
        }
    }
    return null
}
