// The widgets of the bots and of their work, each as its approved drawing.
package anarchy.app.widgets

import anarchy.app.R
import anarchy.shared.generated.Icons
import anarchy.shared.glance.Card
import anarchy.shared.glance.Count
import anarchy.shared.glance.Scene
import anarchy.shared.glance.Stage
import anarchy.shared.glance.Tap
import androidx.compose.runtime.Composable
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.glance.GlanceModifier
import androidx.glance.LocalContext
import androidx.glance.LocalSize
import androidx.glance.action.clickable
import androidx.glance.layout.Alignment
import androidx.glance.layout.Column
import androidx.glance.layout.Row
import androidx.glance.layout.Spacer
import androidx.glance.layout.fillMaxSize
import androidx.glance.layout.fillMaxWidth
import androidx.glance.layout.height
import androidx.glance.layout.padding
import androidx.glance.layout.size
import androidx.glance.layout.width

/** Narrower than this, the small drawing; lower than this, the one of one line. */
internal const val NARROW = 250
internal const val LOW = 110

/** Room for what is inside the card. */
@Composable
internal fun inside(): Dp = LocalSize.current.width - (PADDING * 2).dp

@Composable
fun Note(
    paint: Paint,
    note: Scene.Note,
) {
    val size = LocalSize.current
    val words = "${note.title}, ${note.note}"
    val art = @Composable { side: Int ->
        val drawn = note.art
        Picture(if (drawn == null) paint.mark(side) else paint.icon(drawn, side, note.color), side)
    }
    Surface(paint, note.tap, words, padding = if (size.height < LOW.dp) LOW_PADDING else PADDING) {
        if (size.height < LOW.dp) {
            Row(GlanceModifier.fillMaxSize(), verticalAlignment = Alignment.CenterVertically) {
                art(32)
                Gap(12)
                Column {
                    Say(paint, note.title, Type.Strong, inside() - 44.dp)
                    Say(paint, note.note, Type.Note, inside() - 44.dp, paint.color { muted })
                }
            }
        } else {
            Column(GlanceModifier.fillMaxSize()) {
                art(44)
                Spacer(GlanceModifier.defaultWeight())
                Say(paint, note.title, Type.Title, inside(), lines = 2)
                Say(paint, note.note, Type.Note, inside(), paint.color { muted }, lines = 3)
            }
        }
    }
}

@Composable
fun Ask(
    paint: Paint,
    ask: Scene.Ask,
) {
    val size = LocalSize.current
    val words = paint.words
    val said = "${words.talk}, ${words.app_withBot(ask.name)}"
    when {
        size.height < LOW.dp -> {
            Surface(paint, ask.open, said, padding = LOW_PADDING) {
                Row(GlanceModifier.fillMaxSize(), verticalAlignment = Alignment.CenterVertically) {
                    FaceOf(paint, ask.face, 44)
                    Gap(10)
                    Column(GlanceModifier.defaultWeight()) {
                        Say(paint, ask.line, Type.Body, size.width - 130.dp, paint.color { muted })
                    }
                    Disc(paint, Icons.mic, paint.color { field }, paint.color { ink }, words.talk, ask.talk)
                }
            }
        }

        size.width < NARROW.dp -> {
            // "Falar": the whole of it listens.
            Surface(paint, ask.talk, said) {
                Column(GlanceModifier.fillMaxSize()) {
                    FaceOf(paint, ask.face, 64)
                    Spacer(GlanceModifier.defaultWeight())
                    Row(GlanceModifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                        Column(GlanceModifier.defaultWeight()) {
                            Say(paint, words.talk, Type.Title, inside() - 52.dp)
                            Say(paint, words.app_withBot(ask.name), Type.Note, inside() - 52.dp, paint.color { muted })
                        }
                        Disc(paint, Icons.mic, paint.color { violet }, paint.color { card }, words.talk, ask.talk)
                    }
                }
            }
        }

        else -> {
            Surface(paint, ask.open, said) {
                Column(GlanceModifier.fillMaxSize()) {
                    Row(
                        GlanceModifier
                            .fillMaxWidth()
                            .height(52.dp)
                            .shape(R.drawable.widget_round_26, paint.color { field })
                            .padding(horizontal = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        FaceOf(paint, ask.face, 36)
                        Gap(12)
                        Column(GlanceModifier.defaultWeight()) {
                            Say(paint, ask.line, Type.Body, inside() - 110.dp, paint.color { muted })
                        }
                        Disc(paint, Icons.mic, paint.color { violet }, paint.color { card }, words.talk, ask.talk, size = 40)
                    }
                    Spacer(GlanceModifier.defaultWeight())
                    val each = (inside() - 8.dp * (ask.shortcuts.size - 1)) / ask.shortcuts.size
                    Row(GlanceModifier.fillMaxWidth()) {
                        ask.shortcuts.forEachIndexed { at, shortcut ->
                            if (at > 0) Gap(8)
                            Column(
                                GlanceModifier
                                    .width(each)
                                    .height(68.dp)
                                    .shape(R.drawable.widget_round_18, paint.color { field })
                                    .clickable(paint.action(shortcut.tap))
                                    .said(shortcut.label),
                                horizontalAlignment = Alignment.CenterHorizontally,
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                IconOf(paint, shortcut.art, 28, shortcut.color)
                                Gap(4)
                                Say(paint, shortcut.label, Type.Small, each - 8.dp)
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
fun One(
    paint: Paint,
    one: Scene.One,
) = Surface(paint, one.open, "${one.name}, ${one.line}") {
    Column(GlanceModifier.fillMaxSize()) {
        FaceOf(paint, one.face, 64)
        Spacer(GlanceModifier.defaultWeight())
        Say(paint, one.name, Type.Title, inside())
        Say(paint, one.line, Type.Note, inside(), paint.color(one.tone), lines = 2)
    }
}

@Composable
fun Team(
    paint: Paint,
    team: Scene.Team,
) {
    val words = paint.words
    val shown = team.bots.take((inside().value / 64).toInt().coerceIn(1, team.bots.size.coerceAtLeast(1)))
    Surface(paint, Tap.Open("#/"), words.yourBots) {
        Column(GlanceModifier.fillMaxSize()) {
            Row(GlanceModifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                Column(GlanceModifier.defaultWeight()) { Say(paint, words.yourBots, Type.Title, inside() / 2) }
                Say(paint, team.waiting, Type.Label, inside() / 2, paint.color { orangeInk })
            }
            Spacer(GlanceModifier.defaultWeight())
            Row(GlanceModifier.fillMaxWidth()) {
                shown.forEach { bot ->
                    val each = inside() / shown.size
                    Column(
                        GlanceModifier.width(each).clickable(paint.action(bot.open)).said(bot.name),
                        horizontalAlignment = Alignment.CenterHorizontally,
                    ) {
                        FaceOf(paint, bot.face, 52)
                        Gap(6)
                        Say(paint, bot.name, Type.Label, each - 4.dp)
                    }
                }
            }
        }
    }
}

@Composable
fun Said(
    paint: Paint,
    said: Scene.Said,
) = Surface(paint, said.open, "${said.title}, ${said.line}", said.since, marked = said.waits) {
    Column(GlanceModifier.fillMaxSize()) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            FaceOf(paint, said.face, 52)
            Gap(12)
            Column {
                Say(paint, said.title, Type.Title, inside() - 64.dp, lines = 2)
                val tone = if (said.waits) paint.color { orangeInk } else paint.color { muted }
                // With very large letters the second line would push the buttons out of the card.
                val line = (Type.Note.line * LocalContext.current.resources.configuration.fontScale).toInt()
                val lines = if (said.keys.isEmpty() || fitting(PRESS, line) > 2) 2 else 1
                Say(paint, said.line, Type.Note, inside() - 64.dp, tone, lines = lines)
            }
        }
        Spacer(GlanceModifier.defaultWeight())
        Presses(paint, said.keys, inside())
    }
}

@Composable
fun Board(
    paint: Paint,
    board: Scene.Board,
) {
    val room = LocalSize.current.height - (PADDING * 2 + 36 + 8 + 60).dp
    val cards = board.cards.take((room.value / 72).toInt().coerceAtLeast(0))
    val said = (listOf(board.title) + board.counts.map { "${it.number} ${it.label}" }).joinToString(", ")
    Surface(paint, board.open, said, board.since) {
        Column(GlanceModifier.fillMaxSize()) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                IconOf(paint, Icons.squareKanban, 36, "violet")
                Gap(10)
                Say(paint, board.title, Type.Title, inside() - 46.dp)
            }
            Gap(8)
            Counts(paint, board.counts)
            if (cards.isNotEmpty()) {
                Column(GlanceModifier.fillMaxWidth()) { cards.forEach { CardRow(paint, it) } }
            }
        }
    }
}

@Composable
private fun Counts(
    paint: Paint,
    counts: List<Count>,
) {
    val each = (inside() - 6.dp * (counts.size - 1)) / counts.size
    Row(GlanceModifier.fillMaxWidth()) {
        counts.forEachIndexed { at, count ->
            if (at > 0) Gap(6)
            val marked = count.marked && count.number > 0
            val fill = paint.color(if (marked) "orangeSoft" else "field")
            val ink = if (marked) "orangeInk" else "ink"
            Column(
                GlanceModifier.width(each).height(60.dp).shape(R.drawable.widget_round_18, fill),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Say(paint, count.number.toString(), Type.Title, each, paint.color(ink))
                Say(paint, count.label, Type.Small, each - 4.dp, paint.color(if (marked) ink else "muted"))
            }
        }
    }
}

@Composable
private fun CardRow(
    paint: Paint,
    card: Card,
) = Column {
    Gap(8)
    Row(
        GlanceModifier
            .fillMaxWidth()
            .height(64.dp)
            .shape(R.drawable.widget_round_20, paint.color { field })
            .clickable(paint.action(card.open))
            .padding(horizontal = 12.dp)
            .said("${card.title}, ${card.line}"),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        FaceOf(paint, card.face, 40)
        Gap(12)
        Column {
            Say(paint, card.title, Type.Strong, inside() - 80.dp)
            Say(paint, card.line, Type.Note, inside() - 80.dp, paint.color(card.tone))
        }
    }
}

@Composable
fun Progress(
    paint: Paint,
    progress: Scene.Progress,
) = Surface(paint, progress.open, "${progress.title}, ${progress.count}") {
    Column(GlanceModifier.fillMaxSize()) {
        Row(GlanceModifier.fillMaxWidth()) {
            Column(GlanceModifier.defaultWeight()) { Say(paint, progress.title, Type.Title, inside() - 70.dp) }
            Say(paint, progress.count, Type.Note, 70.dp, paint.color { muted })
        }
        Spacer(GlanceModifier.defaultWeight())
        val count = progress.stages.size.coerceAtLeast(1)
        val each = (inside() - 14.dp * (count - 1)) / count
        Row(GlanceModifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            progress.stages.forEachIndexed { at, stage ->
                if (at > 0) Picture(paint.icon(Icons.chevronRight, 14), 14, tint = paint.color { muted })
                StageOf(paint, stage, each)
            }
        }
        Spacer(GlanceModifier.defaultWeight())
    }
}

@Composable
private fun StageOf(
    paint: Paint,
    stage: Stage,
    width: Dp,
) = Column(GlanceModifier.width(width).said(stage.label), horizontalAlignment = Alignment.CenterHorizontally) {
    val face = stage.face
    if (face == null) {
        val round = R.drawable.widget_oval
        Outlined(paint, round, round, paint.color { outline }, 2, GlanceModifier.size(44.dp)) {
            Say(paint, paint.words.you, Type.Small, 40.dp)
        }
    } else {
        FaceOf(paint, face, 44)
    }
    Gap(6)
    Say(paint, stage.label, Type.Label, width)
}
