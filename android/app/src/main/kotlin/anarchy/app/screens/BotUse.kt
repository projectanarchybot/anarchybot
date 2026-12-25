// Who of the house uses a bot, and who of them may change it (web/src/agents/BotUseCard.svelte).
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Choice
import anarchy.app.ui.Menu
import anarchy.app.ui.Option
import anarchy.app.ui.Say
import anarchy.shared.contract.BotPageCommands
import anarchy.shared.contract.BotPeople
import anarchy.shared.contract.BotUser
import anarchy.shared.contract.Person
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.pageWords
import anarchy.shared.state.PageQuestions
import anarchy.shared.state.TeamState
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp

@Composable
internal fun BotUseCard(
    activity: MainActivity,
    state: TeamState,
    id: String,
    name: String,
) {
    val pages = pageWords()
    val colors = LocalColors.current
    LaunchedEffect(id) { activity.graph.tell { read(PageQuestions.botPeople(id)) } }
    val told = state.readAs("botPeople:$id", BotPeople.serializer())
    val sent = rememberSent(told)
    val use = sent.value(told)?.takeIf { it.sets } ?: return
    var failure by rememberSaveable { mutableStateOf("") }

    fun save(next: BotPeople) {
        failure = ""
        sent.send(activity, next, BotPageCommands.setBotPeople(id, next.audience, next.people), { failure = it }) {
            activity.graph.tell { read(PageQuestions.botPeople(id)) }
        }
    }
    TitledCard(Icons.users, "violet", pages.botUse_title(name)) {
        Failure(failure)
        val audiences =
            listOf(
                "mine" to pages.botUse_audience_mine,
                "everybody" to pages.botUse_audience_everybody,
                "chosen" to pages.botUse_audience_chosen,
            )
        audiences.forEach { (audience, label) ->
            Option(
                label,
                use.audience == audience,
                { save(use.copy(audience = audience)) },
                Modifier.background(colors.field, RoundedCornerShape(16.dp)).padding(horizontal = 14.dp),
            )
        }
        if (use.audience != "chosen") return@TitledCard
        // Whoever a bot is of uses it anyway, and so does who says it of one that is nobody's.
        val owner = use.owner ?: state.me ?: "owner"
        state.workspace
            ?.people
            .orEmpty()
            .withIndex()
            .filter { it.value.id != owner }
            .forEach { (tone, person) ->
                Using(person, tone, use) { changes ->
                    val rest = use.people.filter { it.id != person.id }
                    save(use.copy(audience = "chosen", people = rest + listOfNotNull(changes?.let { BotUser(person.id, it) })))
                }
            }
    }
}

/** One person of the house: `give` is told whether they change the bot, or nothing for not using it. */
@Composable
private fun Using(
    person: Person,
    tone: Int,
    use: BotPeople,
    give: (Boolean?) -> Unit,
) {
    val pages = pageWords()
    val colors = LocalColors.current
    var open by rememberSaveable(person.id) { mutableStateOf(false) }
    val chosen = use.people.find { it.id == person.id }
    val said =
        when {
            chosen == null -> pages.botUse_none
            chosen.changes -> pages.botUse_change
            else -> pages.botUse_use
        }
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = 52.dp)
            .clip(RoundedCornerShape(16.dp))
            .clickable(role = Role.DropdownList) { open = true }
            .testTag("using-${person.id}")
            .semantics { contentDescription = "${pages.botUse_of(person.name)}: $said" },
        Arrangement.spacedBy(12.dp),
        Alignment.CenterVertically,
    ) {
        Initial(person.name, tone)
        Column(Modifier.weight(1f)) {
            Say(person.name, weight = FontWeight.Medium, lines = 1)
            Say(said, size = LetterSizes.s13, color = colors.muted)
        }
        Icon(Icons.chevronDown, colors.muted, size = 18.dp)
    }
    if (open) {
        val choices =
            listOf(
                Choice(pages.botUse_change) { give(true) },
                Choice(pages.botUse_use) { give(false) },
                Choice(pages.botUse_none) { give(null) },
            )
        Menu(pages.botUse_of(person.name), choices, { open = false })
    }
}
