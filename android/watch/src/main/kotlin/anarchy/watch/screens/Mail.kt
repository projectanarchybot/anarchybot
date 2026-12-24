// The e-mail that waits to be read, and the answers the bots wrote that only go by the person's touch.
package anarchy.watch.screens

import anarchy.shared.contract.Commands
import anarchy.shared.contract.MailDraft
import anarchy.shared.contract.MailList
import anarchy.shared.generated.Icons
import anarchy.shared.look.LocalWords
import anarchy.watch.Page
import anarchy.watch.ui.Ball
import anarchy.watch.ui.Both
import anarchy.watch.ui.Line
import anarchy.watch.ui.Pill
import anarchy.watch.ui.Say
import anarchy.watch.ui.Screen
import anarchy.watch.ui.Small
import anarchy.watch.ui.Strong
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.unit.dp
import kotlinx.serialization.builtins.ListSerializer

private val DRAFTS = ListSerializer(MailDraft.serializer())

@Composable
private fun Here.drafts(): List<MailDraft> = asked("mailDrafts", DRAFTS) { Commands.mailDrafts() }.orEmpty()

@Composable
fun Here.Mail() {
    val w = LocalWords.current
    val unread =
        asked("mail", MailList.serializer()) { Commands.unreadMail() }
            ?.messages
            ?.filterNot { it.newsletter }
    val drafts = drafts()
    Screen {
        Strong(unread?.let { w.app_watch_unread(it.size) } ?: appName("email"), 15f, 20f)
        drafts.firstOrNull()?.let { first ->
            Line(w.app_watch_drafts, first.subject, onClick = { open(Page.Draft(first.id)) }, leading = { AppIcon("email") })
        }
        unread?.forEach { message ->
            val from = message.from?.let { it.name?.ifEmpty { null } ?: it.address }.orEmpty()
            Line(from, message.subject, onClick = { open(Page.Phone(w.app_watch_needsPhone, "#/")) }, leading = { AppIcon("email") })
        }
    }
}

@Composable
fun Here.Draft(id: String) {
    val w = LocalWords.current
    val draft = drafts().find { it.id == id }
    var sent by remember { mutableStateOf(false) }
    var refused by remember { mutableStateOf(false) }
    Screen(gap = 9.dp) {
        if (draft == null) return@Screen
        draft.agentId?.let { Face(state.agent(it), 46.dp, "waiting") }
        Say("“${draft.text}”", 15f, 20f)
        if (sent) {
            Small(w.app_watch_sent)
        } else {
            Both {
                draft.conversationId?.let { conversation ->
                    Ball(Icons.mic, w.app_watch_speakToChange, size = 48.dp) { open(Page.Talk(conversationId = conversation)) }
                }
                Pill(w.send, strong = true) {
                    sent = true
                    graph.tell {
                        ask(Commands.sendMailDraft(draft.id, draft.changedAt)) { reply -> if (reply.error != null) refused = true }
                    }
                }
            }
            Small(w.app_watch_speakToChange)
        }
        if (refused) Small(w.app_watch_needsPhone)
    }
}
