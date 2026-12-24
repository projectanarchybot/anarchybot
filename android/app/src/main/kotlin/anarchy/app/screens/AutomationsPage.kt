// The automations on a phone (web/src/automations/AutomationList.svelte): those there are, each with
// its switch, and the ready ones.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Say
import anarchy.app.ui.Tag
import anarchy.app.ui.Toggle
import anarchy.shared.contract.Automation
import anarchy.shared.contract.Commands
import anarchy.shared.contract.Listed
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.BotFace
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.shared.look.pageWords
import anarchy.shared.state.PageQuestions
import anarchy.shared.state.TeamState
import anarchy.shared.state.changed
import anarchy.shared.things.AUTOMATION_EXAMPLES
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp

/** The automations as the server has them, with what still waits to be sent. */
@Composable
internal fun automationsOf(
    activity: MainActivity,
    state: TeamState,
): Listed<Automation>? {
    // Asked again whenever one changes or runs.
    LaunchedEffect(state.workspace?.automationsRev) { activity.graph.tell { read(PageQuestions.automations) } }
    return remember(state.read["automations"], state.writes) {
        state.readAs("automations", Listed.serializer(Automation.serializer()))?.let { it.copy(list = it.list.changed(state.writes)) }
    }
}

@Composable
fun AutomationsScreen(
    activity: MainActivity,
    state: TeamState,
    way: Way,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    val automations = automationsOf(activity, state)
    val botless = state.bots.isEmpty()

    fun open(arg: String) = way.go(Place.Page("automacoes", arg))

    fun turn(
        automation: Automation,
        on: Boolean,
    ) = activity.graph.tell { write(Commands.setAutomation(automation.id, on)) }

    val actions =
        @Composable {
            if (state.participates && !botless) AddButton(pages.automations_add, "addAutomation") { open(NEW_ONE) }
        }
    PageList(activity, state, way, "automacoes", "automations", actions, 2) {
        if (automations == null) return@PageList
        if (automations.list.isEmpty()) {
            item { Say(if (botless) w.noBot_title else pages.automations_none, color = colors.muted) }
        }
        items(automations.list, key = { it.id }) { one ->
            val bot =
                state.agent(
                    one.steps
                        .firstOrNull()
                        ?.agentId
                        .orEmpty(),
                )
            Row(Modifier.fillMaxWidth().heightIn(min = 76.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                Row(
                    Modifier
                        .weight(1f)
                        .clip(RoundedCornerShape(20.dp))
                        .clickable(role = Role.Button) { open(one.id) }
                        .padding(start = 8.dp, top = 12.dp, bottom = 12.dp),
                    Arrangement.spacedBy(12.dp),
                    Alignment.CenterVertically,
                ) {
                    BotFace(bot.shape, colors.named(bot.color), size = 44.dp, state = if (one.on) "listening" else "resting")
                    Column(Modifier.weight(1f)) {
                        Say(one.name, weight = FontWeight.SemiBold, lines = 2)
                        Say(
                            pages.automations_sentence(
                                bot.name,
                                one.steps
                                    .firstOrNull()
                                    ?.task
                                    .orEmpty(),
                            ),
                            size = LetterSizes.s13,
                            color = colors.muted,
                            lines = 2,
                        )
                    }
                }
                if (one.proposed) {
                    Tag(pages.automations_proposal, "orange")
                } else {
                    Toggle(pages.automations_turn(one.name), one.on, state.participates) { turn(one, it) }
                }
            }
        }
        if (state.participates && !botless) {
            item {
                Box(Modifier.padding(start = 10.dp, top = 20.dp, bottom = 6.dp)) { Heading(pages.automations_examplesTitle) }
            }
            item {
                val names = pages.automations_examples_name
                val told = pages.automations_examples_does.map { pages.automations_sentence(pages.automations_aBot, it) }
                Examples(state, names.zip(told), AUTOMATION_EXAMPLES.map { it.second }, plain = true) {
                    open("$NEW_ONE:${names.indexOf(it)}")
                }
            }
        }
    }
}
