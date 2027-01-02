// Conversations of this person that leave by themselves, and the sound of what they recorded. Off until
// they turn it on (web/src/settings/LeavingCard.svelte).
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.Entry
import anarchy.app.ui.Pick
import anarchy.app.ui.Sheet
import anarchy.app.ui.Switch
import anarchy.app.ui.Title
import anarchy.app.ui.shortDay
import anarchy.shared.contract.Command
import anarchy.shared.contract.Leaving
import anarchy.shared.contract.MineCommands
import anarchy.shared.contract.OwnState
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.LocalWords
import anarchy.shared.look.pageWords
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag

/** What turning each on begins with. */
private const val FIRST_MONTHS = 12
private const val FIRST_DAYS = 90

@Composable
internal fun LeavingCard(
    activity: MainActivity,
    /** Not in a sheet, which has the name on top already. */
    titled: Boolean = true,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val told = told(activity, MineCommands.leaving(), "leaving", Leaving.serializer())
    val own = told(activity, MineCommands.ownData(), "ownData", OwnState.serializer())
    var listing by rememberSaveable { mutableStateOf(false) }

    fun ask(command: Command) {
        told.answer.failure = ""
        told.answer.ask(activity, w, command, "leaving", Leaving.serializer())
    }

    fun audio(days: Int?) {
        own.answer.failure = ""
        own.answer.ask(activity, w, MineCommands.setAudioDays(days), "ownData", OwnState.serializer())
    }
    val leaving = told.value ?: return
    Card {
        if (titled) Title(pages.settingsPage_groups["antigas"].orEmpty(), size = LetterSizes.s16)
        Failure(told.answer.failure.ifEmpty { own.answer.failure })
        Switch(pages.leaving_title, leaving.months != null, pages.leaving_note) { on ->
            ask(MineCommands.leaveOld(FIRST_MONTHS.takeIf { on }))
        }
        leaving.months?.let { months ->
            Pick(pages.leaving_after, pages.leaving_months.toList(), months.toString()) {
                ask(MineCommands.leaveOld(it.toInt()))
            }
            val first = leaving.conversations.firstOrNull()
            val next =
                first?.let {
                    val day = dayOf(it.on)
                    pages.leaving_leaves(leaving.conversations.count { one -> dayOf(one.on) == day }, w.shortDay(day))
                }
            Entry(next ?: pages.leaving_none, pages.leaving_warned, end = {
                if (first != null) Button(pages.leaving_see, { listing = true }, Modifier.testTag("seeLeaving"), height = BUTTON)
            })
        }
        own.value?.let { state ->
            Switch(pages.leaving_audio, state.audioDays != null, pages.leaving_audioNote) { on -> audio(FIRST_DAYS.takeIf { on }) }
            state.audioDays?.let { days ->
                Pick(pages.leaving_after, pages.leaving_audioDays.toList(), days.toString()) { audio(it.toInt()) }
            }
        }
    }
    if (listing && leaving.conversations.isNotEmpty()) {
        Sheet(pages.leaving_list, { listing = false }) {
            Failure(told.answer.failure)
            leaving.conversations.forEach { one ->
                Entry(one.title, pages.leaving_on(w.shortDay(dayOf(one.on))), end = {
                    Button(
                        pages.leaving_keep,
                        { ask(MineCommands.keepOld(one.conversationId)) },
                        Modifier.described("${pages.leaving_keep}: ${one.title}"),
                        height = BUTTON,
                    )
                })
            }
        }
    }
}
