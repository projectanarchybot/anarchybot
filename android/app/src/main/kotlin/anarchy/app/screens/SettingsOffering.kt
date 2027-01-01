// The section "Sugestões": whether the main bot offers help by itself, how often and about what
// (web/src/settings/OfferCard.svelte).
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.ui.Card
import anarchy.app.ui.Say
import anarchy.app.ui.Segmented
import anarchy.app.ui.Switch
import anarchy.app.ui.Title
import anarchy.shared.contract.Offering
import anarchy.shared.contract.YouCommands
import anarchy.shared.generated.Art
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.BotFace
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.shared.look.pageWords
import anarchy.shared.state.TeamState
import androidx.compose.runtime.Composable
import androidx.compose.ui.unit.dp

private val TOPICS: List<Triple<String, Art, String>> =
    listOf(
        Triple("deadlines", Icons.calendarClock, "orange"),
        Triple("replies", Icons.messages, "green"),
        Triple("next", Icons.listChecks, "blue"),
        Triple("ideas", Icons.sparkle, "violet"),
    )

@Composable
internal fun OfferingSection(
    activity: MainActivity,
    state: TeamState,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    // With no bot there is nobody to offer anything.
    val bot = state.assistantId?.let(state::agent) ?: return
    val told = told(activity, YouCommands.offering(), "offering", Offering.serializer())
    val offering = told.value ?: return

    // Shown at once and each over the one before it, so that two touches in a row both hold.
    fun change(next: Offering) {
        told.answer.value = next
        told.answer.failure = ""
        told.answer.ask(activity, w, YouCommands.offering(next), "offering", Offering.serializer())
    }
    Failure(told.answer.failure)
    Card {
        Switch(
            pages.offering_ofBot(bot.name),
            offering.on,
            pages.offering_approval,
            lead = { BotFace(bot.shape, colors.named(bot.color), size = 40.dp) },
        ) { change(offering.copy(on = it)) }
        Segmented(
            pages.offering_reach,
            REACHES.map { it to pages.reachName(it) },
            offering.reach,
            { change(offering.copy(reach = it)) },
        )
        Say(pages.offering_howMany(timesOf(offering.reach)), size = LetterSizes.s13, color = colors.muted)
        if (offering.halved) Say(pages.offering_halved, size = LetterSizes.s13, color = colors.muted)
    }
    Card {
        Title(pages.settingsPage_groups["temas"].orEmpty(), size = LetterSizes.s16)
        TOPICS.forEach { (topic, icon, tone) ->
            Switch(
                pages.offering_topics_name[topic].orEmpty(),
                topic in offering.topics,
                pages.offering_topics_example[topic].orEmpty(),
                lead = { Icon(icon, colors.named(tone), size = 28.dp, lit = true) },
            ) { on -> change(offering.copy(topics = if (on) offering.topics + topic else offering.topics - topic)) }
        }
    }
    QuietCard(activity, toggle = false)
    Say(pages.offering_spends, size = LetterSizes.s13, color = colors.muted)
}
