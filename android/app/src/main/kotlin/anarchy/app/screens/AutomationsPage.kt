// The automations on a phone (web/src/automations/AutomationList.svelte): those there are, each with
// its switch, and the ready ones.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.Say
import anarchy.app.ui.Tag
import anarchy.app.ui.Toggle
import anarchy.shared.contract.Automation
import anarchy.shared.contract.Listed
import anarchy.shared.contract.PageCommands
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.pageWords
import anarchy.shared.state.PageQuestions
import anarchy.shared.state.TeamState
import anarchy.shared.state.changed
import anarchy.shared.things.AUTOMATION_EXAMPLES
import androidx.compose.foundation.clickable
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp

/** What the address of a new one begins with, with the place of a ready one after it. */
internal const val NEW_AUTOMATION = "new"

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
    ) = activity.graph.tell { write(PageCommands.setAutomation(automation.id, on)) }

    val actions =
        @Composable {
            if (state.participates && !botless) AddButton(pages.automations_add, "addAutomation") { open(NEW_AUTOMATION) }
        }
    PageList(activity, state, way, "automacoes", "automations", actions, 12) {
        if (automations == null) return@PageList
        if (automations.list.isEmpty()) {
            item { Say(if (botless) w.noBot_title else pages.automations_none, color = colors.muted) }
        }
        items(automations.list, key = { it.id }) { one ->
            val bot = state.agent(one.steps.firstOrNull()?.agentId.orEmpty())
            val end =
                @Composable {
                    if (one.proposed) {
                        Tag(pages.automations_proposal, "orange")
                    } else {
                        Toggle(pages.automations_turn(one.name), one.on, state.participates) { turn(one, it) }
                    }
                }
            Card(Modifier.clickable(role = Role.Button) { open(one.id) }) {
                Faced(bot, 44.dp, after = end) {
                    Say(one.name, weight = FontWeight.SemiBold, lines = 2)
                    Say(
                        pages.automations_sentence(bot.name, one.steps.firstOrNull()?.task.orEmpty()),
                        size = LetterSizes.s13,
                        color = colors.muted,
                        lines = 2,
                    )
                }
            }
        }
        if (state.participates && !botless) {
            item { Heading(pages.automations_examplesTitle) }
            items(AUTOMATION_EXAMPLES.indices.toList(), key = { "example-$it" }) { at ->
                val name = pages.automations_examples_name[at]
                Card {
                    Say(name, weight = FontWeight.SemiBold)
                    Say(
                        pages.automations_sentence(pages.automations_aBot, pages.automations_examples_does[at]),
                        size = LetterSizes.s13,
                        color = colors.muted,
                    )
                    Button(
                        w.use,
                        { open("$NEW_AUTOMATION:$at") },
                        Modifier.semantics { contentDescription = w.useNamed(name) },
                        height = 44.dp,
                    )
                }
            }
        }
    }
}
