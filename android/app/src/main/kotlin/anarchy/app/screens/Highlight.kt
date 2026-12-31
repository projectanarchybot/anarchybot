// One ready bot of ours, shown large over a garden that stays still (web/src/shop/Highlight.svelte).
package anarchy.app.screens

import anarchy.app.ui.Button
import anarchy.app.ui.Look
import anarchy.app.ui.Say
import anarchy.app.ui.Tag
import anarchy.shared.contract.ReadyBot
import anarchy.shared.generated.LetterSizes
import anarchy.shared.generated.PageWords
import anarchy.shared.look.BotFace
import anarchy.shared.look.LocalColors
import anarchy.shared.look.named
import anarchy.shared.state.TeamState
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlin.math.PI
import kotlin.math.sin

private val TALL = 168.dp
private const val PICTURE_HEIGHT = 196f
private const val STEPS = 70

/** A hill of the garden: a wave across a picture 700 wide and 196 tall. */
private class Hill(
    val base: Float,
    val height: Float,
    val turns: Float,
    val phase: Float,
    val fill: Color,
)

private val BACK =
    listOf(Hill(129.3f, 10.35f, 1.1f, 0.6f, Color(0xff5db783)), Hill(150f, 8.05f, 1.4f, 2.4f, Color(0xff238a5b)))
private val FRONT = Hill(173f, 4.6f, 2f, 1f, Color(0xff2a1e46))
private val STEM = Color(0xff0e5a3a)
private val SHADE = Color(0xff0e2a22)

/** The flowers are bots on stems: where each stands, how tall its stem is and how big it is. */
private class Flower(
    val shape: String,
    val color: String,
    val at: Float,
    val foot: Float,
    val stem: Float,
    val size: Float,
)

private val FLOWERS =
    listOf(
        Flower("arch", "orange", 0.12f, 27.6f, 39f, 34.5f),
        Flower("shield", "pink", 0.33f, 25.3f, 27.6f, 28.75f),
        Flower("burst", "yellow", 0.55f, 25.3f, 46f, 38f),
        Flower("clover", "blue", 0.76f, 25.3f, 27.6f, 31f),
        Flower("petals", "violet", 0.93f, 27.6f, 41.4f, 33.4f),
    )

private fun DrawScope.hill(hill: Hill) {
    val path = Path()
    path.moveTo(0f, size.height)
    repeat(STEPS + 1) { step ->
        val wave = hill.base + sin(step.toFloat() / STEPS * PI.toFloat() * 2 * hill.turns + hill.phase) * hill.height
        path.lineTo(step * size.width / STEPS, wave * size.height / PICTURE_HEIGHT)
    }
    path.lineTo(size.width, size.height)
    path.close()
    drawPath(path, hill.fill)
}

@Composable
fun Highlight(
    state: TeamState,
    pages: PageWords,
    bot: ReadyBot,
    see: () -> Unit,
) {
    val colors = LocalColors.current
    val dark = colors.ink.red > colors.window.red
    val title = pages.ready_cards_title[bot.key].orEmpty()
    val label = pages.shop_highlight
    BoxWithConstraints(
        Modifier
            .fillMaxWidth()
            .heightIn(min = TALL)
            .clip(RoundedCornerShape(24.dp))
            .background(
                Brush.verticalGradient(
                    if (dark) listOf(Color(0xff16233f), Color(0xff2c4a55)) else listOf(Color(0xffcfe8ff), Color(0xfffdf3dc)),
                ),
            ).semantics { contentDescription = label },
    ) {
        val wide = maxWidth
        Canvas(Modifier.matchParentSize()) {
            drawCircle(if (dark) Color(0xfff3f0e2) else Color(0xffffc94d), 24.dp.toPx(), Offset(size.width * 0.78f, 76.dp.toPx()))
            BACK.forEach { hill(it) }
        }
        Box(Modifier.matchParentSize().clearAndSetSemantics {}) {
            FLOWERS.forEach { flower ->
                Box(
                    Modifier
                        .align(Alignment.BottomStart)
                        .offset(x = wide * flower.at - (flower.size / 2).dp, y = -flower.foot.dp)
                        .width(flower.size.dp)
                        .height((flower.stem + flower.size * 0.55f).dp),
                ) {
                    Box(
                        Modifier
                            .align(Alignment.BottomCenter)
                            .width((flower.size * 0.08f).dp)
                            .height(flower.stem.dp)
                            .background(STEM, RoundedCornerShape(2.dp)),
                    )
                    BotFace(flower.shape, colors.named(flower.color), Modifier.size(flower.size.dp), flower.size.dp, "resting")
                }
            }
        }
        // The words are read over the dark side of the picture.
        Canvas(Modifier.matchParentSize()) {
            hill(FRONT)
            drawRect(
                Brush.horizontalGradient(
                    0f to SHADE.copy(alpha = 0.95f),
                    0.3f to SHADE.copy(alpha = 0.88f),
                    0.5f to SHADE.copy(alpha = 0.6f),
                    0.66f to SHADE.copy(alpha = 0.25f),
                    0.82f to SHADE.copy(alpha = 0f),
                ),
            )
        }
        Column(Modifier.width(260.dp).heightIn(min = TALL).padding(horizontal = 20.dp, vertical = 16.dp), Arrangement.spacedBy(4.dp)) {
            Say(title, size = LetterSizes.s20, color = Color.White, weight = FontWeight.SemiBold)
            Say(pages.ready_cards_detail[bot.key].orEmpty(), color = Color.White)
            if (owned(state, pages, bot)) {
                Tag(pages.ready_owned, "green")
            } else if (state.participates) {
                val said = "${pages.shop_see}: $title"
                Button(pages.shop_see, see, Modifier.semantics { contentDescription = said }, Look.Light, 44.dp)
            }
        }
    }
}
