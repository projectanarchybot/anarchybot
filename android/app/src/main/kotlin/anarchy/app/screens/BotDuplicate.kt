// A copy of a bot (web/src/sharing/TakeAlong.svelte): what goes along is chosen, and what never does
// is said.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Check
import anarchy.app.ui.Say
import anarchy.app.ui.Sheet
import anarchy.app.ui.Submit
import anarchy.shared.contract.Agent
import anarchy.shared.contract.BotCommands
import anarchy.shared.contract.BotDownload
import anarchy.shared.contract.Wire
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.pageWords
import anarchy.shared.state.newId
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue

@Composable
internal fun BotDuplicate(
    activity: MainActivity,
    bot: Agent,
    onClose: () -> Unit,
    failed: (String) -> Unit,
    made: (String) -> Unit,
) {
    val w = LocalWords.current
    val pages = pageWords()
    var has by remember { mutableStateOf<BotDownload?>(null) }
    var skills by rememberSaveable { mutableStateOf(true) }
    var tasks by rememberSaveable { mutableStateOf(true) }
    LaunchedEffect(bot.id) {
        activity.graph.tell {
            askOnce(BotCommands.botFile(bot.id)) { reply ->
                val told = reply.body["botDownload"]
                if (told == null) {
                    failed(w.refusal[reply.reason] ?: reply.error.orEmpty())
                } else {
                    has = Wire.decodeFromJsonElement(BotDownload.serializer(), told)
                }
            }
        }
    }
    val learned = has?.skills ?: 0
    val arranged = has?.tasks ?: 0
    Sheet(pages.sharing_alongTitle(bot.name), onClose) {
        Check(pages.sharing_face, on = true, enabled = false)
        Check(
            pages.sharing_knows,
            skills && learned > 0,
            has?.let { pages.sharing_learned(it.skills) }.orEmpty(),
            learned > 0,
        ) { skills = it }
        Check(
            pages.sharing_tasks,
            tasks && arranged > 0,
            has?.let { pages.sharing_arriveOffCount(it.tasks) }.orEmpty(),
            arranged > 0,
        ) { tasks = it }
        Say(pages.sharing_never, size = LetterSizes.s13, color = LocalColors.current.muted)
        Submit(pages.sharing_duplicate, {
            onClose()
            val id = newId()
            val copy = BotCommands.duplicateBot(bot.id, id, skills && learned > 0, tasks && arranged > 0)
            activity.change(copy, failed) { made(id) }
        }, enabled = has != null)
    }
}
