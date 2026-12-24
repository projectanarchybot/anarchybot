// What the page of e-mail tells apart without any bot (web/src/mail/groups.ts): replies to approve,
// what was not answered, what arrived and the newsletters.
package anarchy.shared.things

import anarchy.shared.contract.MailAwaited
import anarchy.shared.contract.MailDraft
import anarchy.shared.contract.MailHead

/** After sending what answers nothing, the person is reminded when this many days pass. */
const val CHASE_DAYS = 5

private val MAILBOX = Regex("^\\s*(.*?)\\s*<([^<>]*)>\\s*$")

fun addressOf(written: String): String = MAILBOX.find(written)?.groupValues?.get(2) ?: written.trim()

/** The name in "Name <address>", or what was written when there is none. */
fun nameOf(written: String): String =
    MAILBOX
        .find(written)
        ?.groupValues
        ?.get(1)
        ?.ifEmpty { null } ?: addressOf(written)

/** A draft with the message it answers, when that is among the arrived. */
class Ready(
    val draft: MailDraft,
    val answered: MailHead?,
)

class MailGroups(
    val ready: List<Ready>,
    val waiting: List<MailAwaited>,
    val arrived: List<MailHead>,
    val newsletters: List<MailHead>,
)

fun groupMail(
    inbox: List<MailHead>,
    drafts: List<MailDraft>,
    awaited: List<MailAwaited>,
    account: String? = null,
    search: String = "",
): MailGroups {
    val wanted = search.trim().lowercase()

    fun found(vararg words: String?) = wanted.isEmpty() || words.any { it?.lowercase()?.contains(wanted) == true }

    fun ofAccount(id: String) = account == null || id == account

    val messages = inbox.associateBy { it.id }
    val answered = drafts.mapNotNull { it.answers }.toSet()
    val chased = drafts.mapNotNull { it.inReplyTo }.toSet()
    val here =
        inbox.filter { ofAccount(it.accountId) && it.id !in answered && found(it.from.name, it.from.address, it.subject) }
    // While something is looked for, nothing stays folded away.
    val (newsletters, arrived) = here.partition { wanted.isEmpty() && !it.seen && it.newsletter && it.unsubscribe }
    val ready =
        drafts
            .map { Ready(it, it.answers?.let(messages::get)) }
            .filter {
                ofAccount(it.draft.accountId) &&
                    found(*it.draft.to.toTypedArray(), it.draft.subject, it.draft.text, it.answered?.from?.name, it.answered?.subject)
            }
    val waiting = awaited.filter { ofAccount(it.accountId) && it.messageId !in chased && found(it.name, it.recipient, it.subject) }
    return MailGroups(ready, waiting, arrived, newsletters)
}
