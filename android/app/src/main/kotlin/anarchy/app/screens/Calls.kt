// The calls outside their own screen: the card of one in its conversation, the pill of the one that
// goes on, here or on another device, and the screen of one that rings.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.call.LiveCall
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.IconButton
import anarchy.app.ui.Look
import anarchy.app.ui.Say
import anarchy.app.ui.stopwatch
import anarchy.app.ui.writtenAt
import anarchy.shared.contract.Agent
import anarchy.shared.contract.CallRecord
import anarchy.shared.contract.Ongoing
import anarchy.shared.contract.Ringing
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSize
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.BotFace
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.shared.state.TeamState
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import kotlin.math.roundToInt

private const val MINUTE_MS = 60_000.0

/** A call that ended: how long, what came of it, what was made and, under it, what was said. */
@Composable
fun CallCard(
    call: CallRecord,
    open: Boolean,
    toggle: () -> Unit,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    val minutes = ((call.endedAt - call.startedAt) / MINUTE_MS).roundToInt()
    val title = if (minutes < 1) w.call_short else w.call_length(minutes)
    Card(Modifier.testTag("callCard").semantics { paneTitle = title }) {
        CardTop(title, call.startedAt)
        call.summary?.let { Say(it) }
        if (call.arranged.isNotEmpty()) {
            Column {
                call.arranged.forEach { one ->
                    Row(
                        Modifier.heightIn(min = 32.dp),
                        Arrangement.spacedBy(10.dp),
                        Alignment.CenterVertically,
                    ) {
                        Box(Modifier.size(24.dp).background(colors.greenSoft, CircleShape), Alignment.Center) {
                            Icon(Icons.check, colors.greenInk, size = 14.dp)
                        }
                        Say(one)
                    }
                }
            }
        }
        Button(if (open) w.call_hideSaid else w.call_seeSaid, toggle, Modifier.fillMaxWidth(), height = 44.dp)
    }
}

/** What a call or a meeting that ended says first: how long it was and when. */
@Composable
fun CardTop(
    title: String,
    at: Long,
) {
    val colors = LocalColors.current
    Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
        Icon(Icons.phone, colors.violet, size = 40.dp, lit = true)
        Column {
            Say(title, size = LetterSizes.s16, weight = FontWeight.SemiBold)
            Say(writtenAt(at), size = LetterSizes.s13, color = colors.muted)
        }
    }
}

/** What the black pill of a call holds: the face, what is said of it and what can be done. */
@Composable
private fun PillRow(
    agent: Agent,
    modifier: Modifier,
    said: @Composable ColumnScope.() -> Unit,
    actions: @Composable RowScope.() -> Unit,
) {
    Row(modifier, Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
        BotFace(agent.shape, LocalColors.current.named(agent.color), size = 40.dp, state = "listening")
        Column(Modifier.weight(1f), content = said)
        actions()
    }
}

/** The call that goes on here, while the person looks at something else. */
@Composable
fun CallBar(
    state: TeamState,
    call: LiveCall,
    open: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    val view by call.view.collectAsState()
    val agent = state.agent(call.agentId)
    PillRow(
        agent,
        modifier
            .fillMaxWidth()
            .background(colors.pill, CircleShape)
            .padding(8.dp)
            .testTag("callBar"),
        said = {
            Say(w.call_ongoing(agent.name), color = Color.White, weight = FontWeight.SemiBold, lines = 2)
            val since = view.since
            val time = stopwatch(if (since == null) 0 else rememberNow() - since)
            Say("${w.call_states[view.talk.state].orEmpty()} $time", size = LetterSizes.s13, color = colors.pillMuted, lines = 1)
        },
    ) {
        IconButton(Icons.phone, w.call_back, open, size = 44.dp, ink = Color.White)
        IconButton(Icons.phoneOff, w.call_hangUp, { call.hangUp() }, size = 44.dp, ink = Color.White)
    }
}

/** The call the person has on another device, which can be brought to this one. */
@Composable
fun Elsewhere(
    state: TeamState,
    ongoing: Ongoing,
    bring: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    val agent = state.agent(ongoing.agentId)
    LitPill(modifier.fillMaxWidth().testTag("elsewhere")) {
        PillRow(
            agent,
            Modifier.fillMaxWidth().padding(8.dp),
            said = {
                Say(if (ongoing.phone) w.call_onPhone else w.call_onComputer, color = Color.White, weight = FontWeight.SemiBold)
                Say(stopwatch(rememberNow() - ongoing.since), size = LetterSizes.s13, color = colors.pillGreen)
            },
        ) { Button(w.call_bringHere, bring, look = Look.Light, height = 44.dp) }
    }
}

/** A screen with the bot in its middle and the island of what can be done at its foot. */
@Composable
private fun Facing(
    middle: @Composable ColumnScope.() -> Unit,
    controls: @Composable RowScope.() -> Unit,
) {
    val panel = LocalColors.current.panel
    Column(
        Modifier
            .fillMaxSize()
            // All of one colour, under the bars of the system too, which what is around keeps clear.
            .drawBehind { drawRect(panel, Offset(-size.width, -size.height), size * 3f) }
            .padding(horizontal = 12.dp, vertical = 24.dp),
        Arrangement.spacedBy(20.dp),
        Alignment.CenterHorizontally,
    ) {
        Column(
            Modifier.weight(1f),
            Arrangement.spacedBy(20.dp, Alignment.CenterVertically),
            Alignment.CenterHorizontally,
            content = middle,
        )
        Island(Modifier.width(240.dp), controls)
    }
}

/** A bot calls: who it is, and nothing of what about, until the person answers. */
@Composable
fun RingingScreen(
    activity: MainActivity?,
    state: TeamState,
    ringing: Ringing,
    answer: () -> Unit,
    decline: () -> Unit,
    /** What is to be said under who calls. */
    below: @Composable () -> Unit = {},
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    val agent = state.agent(ringing.agentId)
    Facing(
        middle = {
            CallFace(agent, "speaking", still = true, width = 320.dp) { 0f }
            Say(
                w.call_ringing(agent.name),
                Modifier.testTag("ringing"),
                LetterSize(24f, 34f),
                weight = FontWeight.Medium,
                align = TextAlign.Center,
            )
            below()
        },
    ) {
        Control(Icons.phoneOff, w.call_notNow, decline, fill = colors.red)
        Control(Icons.phone, w.call_answer, answer, fill = colors.green)
    }
    // With a screen of the app in front, the recent apps and screenshots do not show who calls about what.
    activity?.let { KeepOut(it, state, ringing.conversationId) }
}

/** A conversation the workspace does not list keeps nothing: its screens stay out of screenshots. */
@Composable
fun KeepOut(
    activity: MainActivity,
    state: TeamState,
    conversationId: String,
) {
    val kept = state.workspace?.conversations?.any { it.id == conversationId } != false
    DisposableEffect(kept) {
        if (!kept) activity.secret(true)
        onDispose { if (!kept) activity.secret(false) }
    }
}

/** A call taken on a locked phone: who is on, for how long, and the buttons. */
@Composable
fun OnLockedScreen(
    state: TeamState,
    call: LiveCall,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    val view by call.view.collectAsState()
    val agent = state.agent(call.agentId)
    Facing(
        middle = {
            CallFace(agent, view.talk.state, view.talk.muted, 320.dp) {
                if (call.view.value.talk.state == "speaking") call.spoken else call.heard
            }
            Say(agent.name, size = LetterSizes.s18, weight = FontWeight.SemiBold)
            val since = view.since
            Say(stopwatch(if (since == null) 0 else rememberNow() - since), color = colors.muted)
        },
    ) {
        MuteControl(call, view.talk.muted)
        Control(Icons.phoneOff, w.call_hangUp, call::hangUp, fill = colors.red)
    }
}
