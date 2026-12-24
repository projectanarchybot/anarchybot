// What is offered ready once an account is linked (web/src/linking/LinkedOffers.svelte). Each is made
// as the example of its app is, and none chooses a bot: the person does.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.Header
import anarchy.app.ui.Look
import anarchy.app.ui.Say
import anarchy.app.ui.Submit
import anarchy.app.ui.Switch
import anarchy.shared.contract.Command
import anarchy.shared.contract.Condition
import anarchy.shared.contract.PageCommands
import anarchy.shared.contract.PathStep
import anarchy.shared.contract.When
import anarchy.shared.generated.AppLooks
import anarchy.shared.generated.LetterSizes
import anarchy.shared.generated.PageWords
import anarchy.shared.generated.Words
import anarchy.shared.look.BotFace
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.shared.look.pageWords
import anarchy.shared.state.TeamState
import anarchy.shared.state.newId
import anarchy.shared.things.newAutomation
import anarchy.shared.things.newRoutine
import anarchy.shared.things.planOf
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import java.time.ZoneId

/** `color` is of the face on its line, which is of no bot of the team; `make` is told its id and the bot. */
private class Offer(
    val color: String,
    val name: String,
    val moment: String,
    val make: (id: String, agentId: String) -> Command,
)

private fun offers(
    w: Words,
    pages: PageWords,
    mail: Boolean,
): List<Offer> {
    fun routine(
        color: String,
        words: Pair<String, String>,
        at: When,
    ) = Offer(color, words.first, briefWhen(w, pages, at)) { id, agentId ->
        val made = newRoutine(id, ZoneId.systemDefault().id)
        PageCommands.putRoutine(planOf(made.copy(name = words.first, task = words.second, `when` = at, agentId = agentId)))
    }

    fun automation(
        color: String,
        event: String,
        name: String,
        moment: String,
        task: String,
        condition: String? = null,
        filters: Map<String, String> = emptyMap(),
    ) = Offer(color, name, moment) { id, agentId ->
        val made =
            newAutomation(id).copy(
                name = name,
                event = event,
                filters = filters,
                onlyIf = condition?.let { Condition("sentence", it) },
                steps = listOf(PathStep(agentId = agentId, task = task)),
            )
        PageCommands.putAutomation(planOf(made))
    }

    val everyDay = (1..7).toList()
    val workdays = (1..5).toList()
    if (mail) {
        return listOf(
            routine("green", exampleWords(pages, "mail"), When("clock", workdays, "08:40")),
            automation(
                "blue",
                "mail_arrived",
                pages.linking_offers_bills_name,
                pages.linking_offers_bills_when,
                pages.linking_offers_bills_task,
                pages.linking_offers_bills_condition,
            ),
            automation(
                "orange",
                "mail_arrived",
                pages.linking_offers_invites_name,
                pages.linking_offers_invites_when,
                pages.linking_offers_invites_task,
                pages.linking_offers_invites_condition,
            ),
        )
    }
    return listOf(
        routine("violet", exampleWords(pages, "morning"), When("clock", everyDay, "07:00")),
        routine("orange", pages.linking_offers_week_name to pages.linking_offers_week_task, When("clock", listOf(7), "18:00")),
        automation(
            "blue",
            "event_soon",
            pages.linking_offers_before_name,
            pages.linking_offers_before_when,
            pages.linking_offers_before_task,
            filters = mapOf("before" to "60"),
        ),
    )
}

@Composable
internal fun LinkedOffers(
    activity: MainActivity,
    state: TeamState,
    mail: Boolean,
    done: () -> Unit,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    val offers = offers(w, pages, mail)
    // Made once, so that pressing again changes the same ones.
    val ids = rememberSaveable { ArrayList(offers.map { newId() }) }
    // One bit for each offer switched on: the first starts on.
    var on by rememberSaveable { mutableIntStateOf(1) }
    var bot by rememberSaveable { mutableStateOf("") }
    BackHandler(onBack = done)
    val app = if (mail) "email" else "agenda"
    val look = AppLooks.getValue(app)
    Column(Modifier.fillMaxSize().testTag("offers")) {
        Header(w.apps[app].orEmpty(), done)
        Column(
            Modifier
                .fillMaxWidth()
                .weight(1f)
                .verticalScroll(rememberScrollState())
                .padding(16.dp),
            Arrangement.spacedBy(12.dp),
        ) {
            Icon(look.icon, colors.named(look.color), size = 64.dp, lit = true)
            val title = if (mail) pages.linking_offers_mailTitle else pages.linking_offers_calendarTitle
            Say(title, size = LetterSizes.s22, weight = FontWeight.SemiBold)
            Say(pages.linking_offers_question, color = colors.muted)
            offers.forEachIndexed { at, offer ->
                val bit = 1 shl at
                val chosen = on and bit != 0
                Card(edge = if (chosen) colors.blue else colors.line) {
                    Switch(offer.name, chosen, offer.moment, { BotFace("clover", colors.named(offer.color), size = 40.dp) }) {
                        on = on xor bit
                    }
                }
            }
            Say(pages.routinesPage_who, weight = FontWeight.Medium)
            BotPick(state, pages.routinesPage_who, bot) { bot = it }
        }
        Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 8.dp), Arrangement.spacedBy(8.dp)) {
            Submit(pages.linking_offers_start, {
                val chosen = offers.indices.filter { on and (1 shl it) != 0 }.map { offers[it].make(ids[it], bot) }
                activity.graph.tell { chosen.forEach { write(it) } }
                done()
            }, enabled = bot.isNotEmpty() || on == 0)
            Button(pages.linking_offers_later, done, Modifier.fillMaxWidth(), Look.Quiet)
        }
    }
}
