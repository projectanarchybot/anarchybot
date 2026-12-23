// The first screen: the bots, what waits for the person, what got ready and the box to ask.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.Look
import anarchy.app.ui.Say
import anarchy.app.ui.Title
import anarchy.app.ui.whenOf
import anarchy.shared.generated.LetterSize
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.BotFace
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.shared.state.TeamState
import anarchy.shared.state.newId
import anarchy.shared.state.stateOf
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import java.util.Calendar

/** The greeting of a phone, which web/src/home/HomePage.svelte writes apart from the sizes. */
private val GREETING = LetterSize(24f, 30f)

@Composable
fun HomeScreen(
    activity: MainActivity,
    state: TeamState,
    way: Way,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    val bots = state.bots
    val main = bots.firstOrNull()
    val requests = state.workspace?.requests.orEmpty()
    val now = System.currentTimeMillis()
    var draft by rememberSaveable { mutableStateOf("") }
    Column(Modifier.fillMaxWidth()) {
        LazyColumn(Modifier.weight(1f).padding(horizontal = 16.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
            item {
                Row(Modifier.padding(top = 12.dp), Arrangement.spacedBy(14.dp), Alignment.CenterVertically) {
                    if (main != null) BotFace(main.shape, colors.named(main.color), size = 60.dp, state = state.stateOf(main.id, now))
                    Column {
                        Title(w.homePage_greeting(Calendar.getInstance().get(Calendar.HOUR_OF_DAY), state.myName), size = GREETING)
                        val working = bots.count { state.stateOf(it.id, now) in setOf("working", "thinking") }
                        Say(
                            // On a phone the requests are on screen right below, so only they are said.
                            w.homePage_summary(if (requests.isEmpty()) working else 0, requests.size),
                            if (requests.isEmpty()) Modifier else Modifier.clickable(role = Role.Button) { way.go(Place.Requests) },
                            color = colors.muted,
                        )
                    }
                }
            }
            item { Line(state) { activity.graph.tell { retryNow() } } }
            if (state.workspace != null && bots.isEmpty()) {
                item {
                    Card {
                        Say(w.app_noBots)
                        Button(w.createBot, { way.go(Place.NewBot) }, Modifier.fillMaxWidth().testTag("newBot"), Look.Strong)
                    }
                }
            }
            if (bots.size > 1) {
                item {
                    Row(Modifier.horizontalScroll(rememberScrollState()), Arrangement.spacedBy(8.dp)) {
                        bots.drop(1).forEach { bot ->
                            Column(
                                Modifier
                                    .width(68.dp)
                                    .clip(RoundedCornerShape(14.dp))
                                    .clickable(role = Role.Button) { way.go(Place.Chat(null, listOf(bot.id))) }
                                    .padding(vertical = 4.dp),
                                horizontalAlignment = Alignment.CenterHorizontally,
                            ) {
                                BotFace(bot.shape, colors.named(bot.color), size = 52.dp, state = state.stateOf(bot.id, now))
                                Say(bot.name, size = LetterSizes.s13, align = TextAlign.Center, lines = 1)
                            }
                        }
                    }
                }
            }
            requestCards(activity, state, way)
            val ready = state.home?.ready.orEmpty()
            if (ready.isNotEmpty()) {
                item { Say(w.homePage_ready, size = LetterSizes.s13, color = colors.muted, weight = FontWeight.Medium) }
                itemsIndexed(ready) { _, one ->
                    Passed(state, one.agentId, one.title, whenOf(one.at)) { way.go(Place.Chat(one.conversationId)) }
                }
            }
            val coming = state.home?.coming.orEmpty()
            if (coming.isNotEmpty()) {
                item { Say(w.homePage_coming, size = LetterSizes.s13, color = colors.muted, weight = FontWeight.Medium) }
                itemsIndexed(coming) { _, one -> Passed(state, one.agentId, one.name, whenOf(one.at), null) }
            }
            if (main != null && requests.isEmpty() && ready.isEmpty()) {
                item {
                    Row(Modifier.horizontalScroll(rememberScrollState()), Arrangement.spacedBy(8.dp)) {
                        w.homePage_suggestions.forEach { Button(it, { draft = it }, height = 40.dp) }
                    }
                }
            }
        }
        if (main != null) {
            AskBox(draft, { draft = it }, Modifier.padding(horizontal = 16.dp, vertical = 4.dp)) {
                val text = draft.trim()
                draft = ""
                val id = newId()
                activity.graph.tell { create(listOf(main.id), text, id) }
                way.go(Place.Chat(id))
            }
        }
        Tabs(way, requests.size)
    }
}

/** A line of something that got ready or is coming. */
@Composable
private fun Passed(
    state: TeamState,
    agentId: String,
    title: String,
    at: String,
    open: (() -> Unit)?,
) {
    val colors = LocalColors.current
    val agent = state.agent(agentId)
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = 56.dp)
            .background(colors.panel, CircleShape)
            .border(1.dp, colors.line, CircleShape)
            .clip(CircleShape)
            .then(if (open == null) Modifier else Modifier.clickable(role = Role.Button, onClick = open))
            .padding(horizontal = 14.dp, vertical = 8.dp),
        Arrangement.spacedBy(10.dp),
        Alignment.CenterVertically,
    ) {
        BotFace(agent.shape, colors.named(agent.color), size = 32.dp)
        Say(title, Modifier.weight(1f), lines = 2)
        Say(at, size = LetterSizes.s13, color = colors.muted)
    }
}
