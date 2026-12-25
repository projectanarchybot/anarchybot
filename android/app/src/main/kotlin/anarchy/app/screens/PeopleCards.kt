// What the page of people says of everybody (web/src/people/SharingCard.svelte and RolesCard.svelte):
// what the person divides with who lives with them, and what each role may do.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Card
import anarchy.app.ui.Say
import anarchy.app.ui.Switch
import anarchy.app.ui.Title
import anarchy.shared.contract.SettingsCommands
import anarchy.shared.generated.Art
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.pageWords
import anarchy.shared.state.PageQuestions
import anarchy.shared.state.TeamState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.builtins.serializer

private class Divided(
    val share: String,
    val art: Art,
    val tone: String,
    val name: String,
    val on: String,
    val alone: String,
)

@Composable
internal fun SharingCard(
    activity: MainActivity,
    state: TeamState,
) {
    val pages = pageWords()
    val colors = LocalColors.current
    LaunchedEffect(Unit) { activity.graph.tell { read(PageQuestions.shares) } }
    val told = state.readAs("shares", ListSerializer(String.serializer()))
    val sent = rememberSent(told)
    val divided = sent.value(told)
    var failure by rememberSaveable { mutableStateOf("") }
    // What of a calendar is of the house is only what is marked so, on or off.
    val rows =
        listOf(
            Divided(
                "shopping",
                Icons.shoppingBasket,
                "violet",
                pages.divides_shopping_name,
                pages.divides_shopping_on,
                pages.divides_alone,
            ),
            Divided("calendar", Icons.calendar, "red", pages.divides_calendar_name, pages.divides_calendar_on, pages.divides_calendar_on),
            Divided("bills", Icons.receipt, "green", pages.divides_bills_name, pages.divides_bills_on, pages.divides_alone),
            Divided("spending", Icons.wallet, "orange", pages.divides_spending_name, pages.divides_spending_on, pages.divides_alone),
        )
    TitledCard(Icons.users, "violet", pages.divides_title) {
        Failure(failure)
        rows.forEach { row ->
            val on = divided?.contains(row.share) == true
            val lead = @Composable { Tile(row.art, row.tone) }
            Switch(row.name, on, if (on) row.on else row.alone, lead, divided != null) { next ->
                failure = ""
                val kept = divided.orEmpty()
                val all = if (next) kept + row.share else kept - row.share
                sent.send(activity, all, SettingsCommands.setShare(row.share, next), { failure = it }) {
                    activity.graph.tell { read(PageQuestions.shares) }
                }
            }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Icon(Icons.lock, colors.muted, size = 18.dp)
            Say(pages.divides_never, size = LetterSizes.s13, color = colors.muted)
        }
    }
}

/** The roles, from the least: each may do what the ones before it may. */
private val ROLES = listOf("viewer", "member", "admin", "owner")

/** What each role may do, as the server holds it. */
@Composable
internal fun RolesCard() {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    val names = ROLES.map { if (it == "admin") pages.people_adminShort else w.people_roles[it].orEmpty() }
    // The least role with each ability.
    val abilities =
        listOf(
            pages.people_abilities_read to 0,
            pages.people_abilities_talk to 1,
            pages.people_abilities_answer to 1,
            pages.people_abilities_agents to 1,
            pages.people_abilities_invite to 2,
            pages.people_abilities_accounts to 3,
        )
    Card(Modifier.testTag("rolesCard"), radius = 24.dp, padding = 20.dp, spacing = 4.dp) {
        Title(pages.people_can, size = LetterSizes.s16)
        Row(Modifier.fillMaxWidth().clearAndSetSemantics {}, verticalAlignment = Alignment.CenterVertically) {
            Box(Modifier.weight(1f))
            names.forEach {
                Say(
                    it,
                    Modifier.width(CELL),
                    LetterSizes.s12,
                    colors.muted,
                    FontWeight.Medium,
                    lines = 1,
                    align = TextAlign.Center,
                    fitted = true,
                )
            }
        }
        abilities.forEach { (ability, least) ->
            val said = names.mapIndexed { at, name -> "$name: ${if (at >= least) pages.people_yes else pages.people_no}" }
            Row(
                Modifier
                    .fillMaxWidth()
                    .heightIn(min = 48.dp)
                    .clearAndSetSemantics { contentDescription = "$ability. ${said.joinToString()}" },
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Say(ability, Modifier.weight(1f), LetterSizes.s13)
                names.indices.forEach { at ->
                    Column(Modifier.width(CELL), horizontalAlignment = Alignment.CenterHorizontally) {
                        if (at >= least) Icon(Icons.check, colors.greenInk, size = 16.dp) else Say("—", color = colors.muted)
                    }
                }
            }
        }
    }
}

private val CELL = 54.dp
