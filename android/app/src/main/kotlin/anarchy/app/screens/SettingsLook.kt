// The section "Aparência e conversa": a conversation that follows what is chosen, the theme, the
// background, the language, and what a conversation has (web/src/settings/sections/Aparencia.svelte).
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Card
import anarchy.app.ui.Divider
import anarchy.app.ui.Entry
import anarchy.app.ui.Pick
import anarchy.app.ui.Say
import anarchy.app.ui.Segmented
import anarchy.app.ui.Switch
import anarchy.app.ui.Title
import anarchy.shared.contract.ServerSettings
import anarchy.shared.contract.YouCommands
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.BotFace
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.shared.look.pageWords
import anarchy.shared.state.PageQuestions
import anarchy.shared.state.TeamState
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.unit.dp

private val TONGUE_WIDE = 152.dp

/** The language the app is in, as the server names it. */
internal fun MainActivity.language() = if (graph.language().startsWith("pt")) "pt-BR" else "en"

@Composable
internal fun LookSection(
    activity: MainActivity,
    state: TeamState,
    settings: ServerSettings?,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    val graph = activity.graph
    val choices = graph.choices
    var failure by rememberSaveable { mutableStateOf("") }
    Sample(state)
    Card {
        Say(pages.settingsPage_groups["tema"].orEmpty(), size = LetterSizes.s13, color = colors.muted)
        Segmented(pages.settingsPage_groups["tema"].orEmpty(), w.themes.toList(), choices.theme, { choices.theme(it) })
        Divider()
        BackgroundChoice(activity, state)
        Divider()
        val tongue = pages.settingsPage_groups["idioma"].orEmpty()
        Entry(tongue, pages.settingsPage_languageNote, end = {
            val tongues = listOf("pt-BR" to w.app_portuguese, "en" to w.app_english)
            Pick(tongue, tongues, activity.language(), Modifier.width(TONGUE_WIDE)) { choices.language(it) }
        })
    }
    val voice = state.owns && state.workspace?.voice == "on"
    val cards = state.owns && settings != null
    if (voice || cards) {
        Card {
            Title(pages.settingsSections_conversation, size = LetterSizes.s16)
            if (voice) VoiceLine(activity)
            if (cards) {
                Failure(failure)
                Switch(pages.conversing_cards, settings.linkCards, pages.conversing_cardsShort) { on ->
                    failure = ""
                    activity.change(YouCommands.setLinkCards(on), { failure = it }) {
                        activity.graph.tell { read(PageQuestions.settings) }
                    }
                }
            }
        }
    }
    Card {
        Switch(pages.mode_title, state.advanced, pages.mode_helpShort) { on ->
            failure = ""
            activity.change(YouCommands.setMode(on), { failure = it })
        }
    }
}

/** A conversation as it looks, answered by the assistant of the person or else the first bot. */
@Composable
private fun Sample(state: TeamState) {
    val pages = pageWords()
    val colors = LocalColors.current
    val bot = state.assistantId?.let(state::agent) ?: state.bots.firstOrNull()
    val shape = RoundedCornerShape(22.dp)
    Column(
        Modifier
            .fillMaxWidth()
            .background(colors.window, shape)
            .border(1.dp, colors.line, shape)
            .padding(16.dp)
            // Only a drawing: its words are not of any conversation.
            .clearAndSetSemantics { contentDescription = pages.settingsSections_sample },
        Arrangement.spacedBy(8.dp),
    ) {
        Say(
            pages.settingsSections_sampleAsk,
            Modifier.align(Alignment.End).background(colors.strong, shape).padding(horizontal = 14.dp, vertical = 10.dp),
            color = colors.onStrong,
        )
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.Bottom) {
            if (bot != null) BotFace(bot.shape, colors.named(bot.color), size = 32.dp)
            Say(
                pages.settingsSections_sampleAnswer,
                Modifier
                    .weight(1f, fill = false)
                    .background(colors.panel, shape)
                    .border(1.dp, colors.line, shape)
                    .padding(horizontal = 14.dp, vertical = 10.dp),
            )
        }
    }
}
