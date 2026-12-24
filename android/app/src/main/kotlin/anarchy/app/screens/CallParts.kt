// The pieces of the screens of a call: the face that moves with the voice, the black island with the
// light around it and its round buttons, and the time counting. As web/src/calls and web/src/ui.
package anarchy.app.screens

import anarchy.app.call.LiveCall
import anarchy.app.ui.Say
import anarchy.shared.contract.Agent
import anarchy.shared.generated.Art
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.BotBody
import anarchy.shared.look.BotFace
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import android.provider.Settings
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import kotlinx.coroutines.delay
import kotlin.math.min

private const val SECOND_MS = 1_000L
private const val LARGEST_NAMES = 1.25f

/** The time, counted by the second. */
@Composable
fun rememberNow(): Long {
    val now by produceState(System.currentTimeMillis()) {
        while (true) {
            value = System.currentTimeMillis()
            delay(SECOND_MS - value % SECOND_MS)
        }
    }
    return now
}

/** 0:42, 12:05, 1:02:33. */
fun stopwatch(ms: Long): String {
    val total = (ms / SECOND_MS).coerceAtLeast(0)
    val hours = total / 3600
    val rest = "%02d".format(total % 60)
    return if (hours > 0) "$hours:%02d:$rest".format(total / 60 % 60) else "${total / 60}:$rest"
}

/** Drawn this often while the bot speaks, and while it listens. */
private const val SPEAKING_MS = 66L
private const val LISTENING_MS = 250L

/** The echoes of the shape, each with its share of the face and how strong it is. */
private val SPEAKING_ECHOES = listOf(0.98f to 0.09f, 0.8f to 0.14f, 0.62f to 0.22f)
private val LISTENING_ECHOES = listOf(0.6f to 0.14f, 0.53f to 0.22f)

/**
 * The bot that is heard, with echoes that move with the voice: `level` says how loud it is now.
 * The state is written beside it, so the drawing says nothing to TalkBack.
 */
@Composable
fun CallFace(
    agent: Agent,
    state: String,
    still: Boolean,
    width: Dp,
    level: () -> Float,
) {
    val colors = LocalColors.current
    val context = LocalContext.current
    val owner = LocalLifecycleOwner.current
    val speaking = state == "speaking"
    val reduced = Settings.Global.getFloat(context.contentResolver, Settings.Global.ANIMATOR_DURATION_SCALE, 1f) == 0f
    val moving = !(reduced || still || state == "onHold")
    val read by rememberUpdatedState(level)
    val heard by produceState(0f, moving, speaking) {
        value = 0f
        if (!moving) return@produceState
        owner.lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
            while (true) {
                value = read()
                delay(if (speaking) SPEAKING_MS else LISTENING_MS)
            }
        }
    }
    val smooth by animateFloatAsState(heard, tween(75), label = "voice")
    val echoes = if (speaking) SPEAKING_ECHOES else LISTENING_ECHOES
    Box(Modifier.size(width).clearAndSetSemantics {}, Alignment.Center) {
        echoes.forEachIndexed { index, (share, strength) ->
            BotBody(
                agent.shape,
                colors.named(agent.color),
                Modifier.graphicsLayer {
                    val grown = 1 + smooth * 0.08f * (echoes.size - index)
                    scaleX = grown
                    scaleY = grown
                    alpha = strength
                },
                size = width * share,
            )
        }
        BotFace(agent.shape, colors.named(agent.color), size = width * 0.46f, state = if (state == "thinking") "thinking" else "listening")
    }
}

/** The light that turns around what is at work, as web/src/ui/Light.svelte draws it. */
private val EDGE = Color(0xFF33383E)
private val LIGHT =
    Brush.sweepGradient(
        0f to EDGE,
        0.38f to EDGE,
        0.52f to Color(0xFF3B8BFF),
        0.64f to Color(0xFF8B72FF),
        0.76f to Color(0xFFFF5FA2),
        0.88f to Color(0xFFFF8A3D),
        1f to EDGE,
    )
private val GLOW = Color(0x478B72FF)
private const val TURN_MS = 2400

/** The black pill of the web with the light around its edge. */
@Composable
fun LitPill(
    modifier: Modifier = Modifier,
    radius: Dp = 36.dp,
    content: @Composable () -> Unit,
) {
    val turn by rememberInfiniteTransition(label = "light").animateFloat(
        0f,
        360f,
        infiniteRepeatable(tween(TURN_MS, easing = LinearEasing)),
        label = "turn",
    )
    val shape = RoundedCornerShape(radius)
    Box(
        modifier
            .shadow(8.dp, shape, ambientColor = GLOW, spotColor = GLOW)
            .clip(shape)
            .background(EDGE)
            .drawBehind { rotate(turn) { drawCircle(LIGHT, radius = size.maxDimension) } }
            .padding(2.dp),
    ) {
        Box(Modifier.background(LocalColors.current.pill, RoundedCornerShape(radius - 2.dp))) { content() }
    }
}

/** The island of the controls of a call. */
@Composable
fun Island(
    modifier: Modifier = Modifier,
    controls: @Composable RowScope.() -> Unit,
) = LitPill(modifier.fillMaxWidth(), radius = 42.dp) {
    // The names stop growing where the largest letters of the web do: past it their words break in two.
    val density = LocalDensity.current
    CompositionLocalProvider(LocalDensity provides Density(density.density, min(density.fontScale, LARGEST_NAMES))) {
        Row(Modifier.fillMaxWidth().padding(horizontal = 8.dp, vertical = 18.dp), content = controls)
    }
}

/** A round button of the island, with its name under it. `pressed` where it stays on or off. */
@Composable
fun RowScope.Control(
    art: Art,
    label: String,
    press: () -> Unit,
    fill: Color = LocalColors.current.pillField,
    ink: Color = Color.White,
    pressed: Boolean? = null,
) {
    val touch =
        if (pressed == null) {
            Modifier.clickable(role = Role.Button, onClick = press)
        } else {
            Modifier.toggleable(pressed, role = Role.Switch) { press() }
        }
    Column(
        Modifier.weight(1f).then(touch).semantics(mergeDescendants = true) { contentDescription = label },
        Arrangement.spacedBy(6.dp),
        Alignment.CenterHorizontally,
    ) {
        Box(Modifier.size(60.dp).background(fill, CircleShape), Alignment.Center) { Icon(art, ink, size = 22.dp) }
        Say(
            label,
            Modifier.fillMaxWidth().clearAndSetSemantics {},
            LetterSizes.s12,
            LocalColors.current.pillMuted,
            FontWeight.Medium,
            lines = 2,
            align = TextAlign.Center,
        )
    }
}

/** The ink on the white of a button of the island that is on. */
private val PRESSED_INK = Color(0xFF101214)

/** A button of the island that stays on: white while it is. */
@Composable
fun RowScope.OnOff(
    art: Art,
    label: String,
    on: Boolean,
    press: () -> Unit,
) = Control(
    art,
    label,
    press,
    fill = if (on) Color.White else LocalColors.current.pillField,
    ink = if (on) PRESSED_INK else Color.White,
    pressed = on,
)

@Composable
fun RowScope.MuteControl(
    call: LiveCall,
    muted: Boolean,
) {
    val w = LocalWords.current
    OnOff(if (muted) Icons.micOff else Icons.mic, if (muted) w.call_muted else w.call_mic, muted) { call.mute() }
}
