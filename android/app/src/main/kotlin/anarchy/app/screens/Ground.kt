// The background a person chose, on the screens that show it: what is chosen now, by the day and the hour, the colours
// over it and its scene as a picture the size it is shown at (web/src/scene/Backdrop.svelte).
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.shared.contract.BACKGROUND
import anarchy.shared.contract.Background
import anarchy.shared.generated.DarkMenuInDark
import anarchy.shared.generated.DarkMenuInLight
import anarchy.shared.generated.DarkPalette
import anarchy.shared.generated.LightMenuInDark
import anarchy.shared.generated.LightMenuInLight
import anarchy.shared.generated.Palette
import anarchy.shared.generated.SceneFrames
import anarchy.shared.generated.SceneLook
import anarchy.shared.generated.SceneLooks
import anarchy.shared.link.LinkState
import anarchy.shared.look.LocalColors
import anarchy.shared.look.SceneBot
import anarchy.shared.look.ScenePicture
import anarchy.shared.look.drawScene
import anarchy.shared.look.hexColor
import anarchy.shared.look.isNight
import anarchy.shared.look.sceneOf
import anarchy.shared.state.Session
import anarchy.shared.state.TeamState
import anarchy.shared.state.stateOf
import android.content.Context
import android.graphics.BitmapFactory
import android.util.LruCache
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.core.view.WindowCompat
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import java.io.File
import java.time.LocalDateTime
import kotlin.math.roundToInt

private const val MINUTE_MS = 60_000L
private const val PICTURES_KEPT = 12

/** As many as the garden has flowers. */
private const val FLOWERS = 5
private const val HALF_LIGHT = 0.5f

/** The head of the first screen over its scene, and where the card under it begins. */
private val HEAD_HEIGHT = 136.dp
private val CARD_FROM = 112.dp

/** Where the scene keeps the size of its things by being drawn wider, not larger. */
private val WIDE = 600.dp

/** Where the photo of the person is kept on the device, which leaving the server erases. */
fun backgroundFolder(context: Context) = File(context.cacheDir, "background")

/** What a screen over the background is painted with. */
class Ground(
    val choice: Background,
    val scene: String,
    val night: Boolean,
    /** Whether the theme of the app is the dark one. */
    val dark: Boolean,
    val photo: ImageBitmap?,
    private val theme: Palette,
) {
    val look: SceneLook = SceneLooks.getValue(scene)[if (night) 1 else 0]
    val shows = !choice.plain

    private val tint = choice.photo?.takeIf { scene == "photo" }?.let { hexColor(it.color) }

    /** The colour of the menu, and what it shades to near its foot. */
    val menu: Color = if (shows) tint ?: look.menu else theme.window
    val end: Color = if (shows) tint ?: look.end else theme.window

    /** What is written over the menu, as `.menu-tone` of the web. */
    val palette: Palette =
        when {
            !shows -> theme
            look.light -> if (dark) LightMenuInDark else LightMenuInLight
            else -> if (dark) DarkMenuInDark else DarkMenuInLight
        }
}

/** The day and the hour of this device, told again only as they change. */
private data class Moment(
    val day: Long,
    val hour: Int,
)

private fun moment() = LocalDateTime.now().let { Moment(it.toLocalDate().toEpochDay(), it.hour) }

/** What the person chose, or the start of it until the server says. */
fun TeamState.background(): Background = runCatching { readAs(BACKGROUND, Background.serializer()) }.getOrNull() ?: Background()

@Composable
fun rememberGround(
    activity: MainActivity,
    state: TeamState,
): Ground {
    val theme = LocalColors.current
    val dark = theme === DarkPalette
    val choice = remember(state.read[BACKGROUND]) { state.background() }
    val now by produceState(moment()) {
        while (true) {
            delay(MINUTE_MS - System.currentTimeMillis() % MINUTE_MS)
            value = moment()
        }
    }
    val scene = sceneOf(choice, now.day)
    val night = isNight(choice.hour, dark, now.hour)
    val session = activity.graph.session
    val taken = choice.photo?.taken?.takeIf { scene == "photo" }
    // Asked again when the server is back.
    val online = state.link == LinkState.Online
    val photo by produceState<ImageBitmap?>(null, taken, session, online) {
        value = if (taken == null || session == null) null else photoKept(activity, session, taken) ?: value
    }
    return remember(choice, scene, night, dark, photo, theme) { Ground(choice, scene, night, dark, photo, theme) }
}

/** The photo of the person, brought from the server once. */
internal suspend fun photoKept(
    context: Context,
    session: Session,
    taken: Long,
): ImageBitmap? {
    val folder = backgroundFolder(context)
    val kept = File(folder, "$taken.webp")
    if (!kept.exists()) {
        val coming = File(folder, "$taken.coming")
        withContext(Dispatchers.IO) { folder.mkdirs() }
        if (!session.download("/background?taken=$taken", coming)) return null
        withContext(Dispatchers.IO) {
            coming.renameTo(kept)
            folder.listFiles()?.filter { it != kept }?.forEach { it.delete() }
        }
    }
    return withContext(Dispatchers.IO) { BitmapFactory.decodeFile(kept.path)?.asImageBitmap() }
}

/** The bots of the person as the flowers of the garden. */
fun flowers(
    state: TeamState,
    scene: String,
): List<SceneBot> {
    if (scene != "garden") return emptyList()
    val now = System.currentTimeMillis()
    return state.bots
        .filterNot { it.id in state.arranged.hidden }
        .take(FLOWERS)
        .map { SceneBot(it.shape, it.color, state.stateOf(it.id, now)) }
}

private val pictures = LruCache<ScenePicture, ImageBitmap>(PICTURES_KEPT)

/** `top`, `head`, `band` or `tile`, in its wide drawing where the place is wide. */
@Composable
fun sceneFrame(name: String): String {
    val width =
        with(LocalDensity.current) {
            LocalWindowInfo.current.containerSize.width
                .toDp()
        }
    return if (width >= WIDE) "wide" + name.replaceFirstChar(Char::uppercase) else name
}

/**
 * The scene of the ground as a picture of `width` by `height`, drawn once, away from the screen. The one before stays
 * until the next is ready.
 */
@Composable
fun scenePicture(
    ground: Ground,
    frame: String,
    width: Dp,
    height: Dp,
    palette: Palette,
    bots: List<SceneBot>,
): ImageBitmap? {
    val context = LocalContext.current.applicationContext
    val (wide, high) = with(LocalDensity.current) { width.toPx().roundToInt() to height.toPx().roundToInt() }
    val wanted =
        ScenePicture(
            ground.scene,
            ground.night,
            frame,
            wide,
            high,
            palette,
            bots,
            ground.photo.takeIf { ground.scene == "photo" },
            ground.menu,
        )
    val drawn by produceState<ImageBitmap?>(pictures[wanted], wanted) {
        if (wide <= 0 || high <= 0) return@produceState
        value = pictures[wanted] ?: withContext(Dispatchers.Default) {
            drawScene(context, wanted, SceneFrames.getValue(frame), ground.look)
        }.also { pictures.put(wanted, it) }
    }
    return drawn
}

/** The icons of the system dark or light, as what is behind them asks, while the screen is on. */
@Composable
fun BarIcons(
    activity: MainActivity,
    darkStatus: Boolean,
    darkNavigation: Boolean,
    /** Whether the theme is the dark one, which is what the other screens go back to. */
    dark: Boolean,
) {
    val view = LocalView.current
    val bars = remember(view) { WindowCompat.getInsetsController(activity.window, view) }
    // Launched, so that it comes after the theme of the app set its own.
    LaunchedEffect(darkStatus, darkNavigation, dark) {
        bars.isAppearanceLightStatusBars = darkStatus
        bars.isAppearanceLightNavigationBars = darkNavigation
    }
    DisposableEffect(dark) {
        onDispose {
            bars.isAppearanceLightStatusBars = !dark
            bars.isAppearanceLightNavigationBars = !dark
        }
    }
}

/**
 * The first screen as a card over the scene, when the person chose to have it behind the whole of it: what shows of it
 * is the head of the screen.
 */
@Composable
fun OverScene(
    activity: MainActivity,
    state: TeamState,
    content: @Composable () -> Unit,
) {
    val ground = rememberGround(activity, state)
    val shown = ground.shows && ground.choice.way == "home"
    val theme = LocalColors.current
    val density = LocalDensity.current
    val width =
        with(density) {
            LocalWindowInfo.current.containerSize.width
                .toDp()
        }
    val insets = WindowInsets.safeDrawing
    val insetTop = with(density) { insets.getTop(this).toDp() }
    val scene =
        if (shown) scenePicture(ground, sceneFrame("head"), width, HEAD_HEIGHT, theme, flowers(state, ground.scene)) else null
    if (shown) BarIcons(activity, ground.look.ink.luminance() < HALF_LIGHT, !ground.dark, ground.dark)
    val behind =
        Modifier.drawBehind {
            scene?.let { drawImage(it, Offset(-insets.getLeft(this, layoutDirection).toFloat(), -insets.getTop(this).toFloat())) }
        }
    val card =
        if (shown) {
            Modifier
                .padding(top = (CARD_FROM - insetTop).coerceAtLeast(8.dp))
                .clip(RoundedCornerShape(topStart = 24.dp, topEnd = 24.dp))
                .background(theme.window)
        } else {
            Modifier
        }
    Box(Modifier.fillMaxSize().then(behind)) {
        Box(Modifier.fillMaxSize().then(card)) { content() }
    }
}
