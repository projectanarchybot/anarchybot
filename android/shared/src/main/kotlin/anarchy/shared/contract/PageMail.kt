// The e-mail of the person, as its page reads it (crates/server: the mail accounts, messages and
// drafts).
package anarchy.shared.contract

import kotlinx.serialization.Serializable

@Serializable
data class MailAccount(
    val id: String,
    val name: String = "",
    val address: String = "",
    val error: String? = null,
)

@Serializable
data class MailContact(
    val name: String = "",
    val address: String = "",
)

/** One message of a list. `unsubscribe`: its list can be left with one press. */
@Serializable
data class MailHead(
    val id: String,
    val accountId: String = "",
    val from: MailContact = MailContact(),
    val subject: String = "",
    val at: Long = 0,
    val seen: Boolean = false,
    val newsletter: Boolean = false,
    val unsubscribe: Boolean = false,
)

/** `failed` names the accounts that did not answer. */
@Serializable
data class MailList(
    val messages: List<MailHead> = emptyList(),
    val failed: List<String> = emptyList(),
)

/** The text is plain; nothing it links to is ever fetched. `cut`: it goes on. */
@Serializable
data class MailMessage(
    val id: String,
    val from: MailContact = MailContact(),
    val subject: String = "",
    val at: Long = 0,
    val text: String = "",
    val cut: Boolean = false,
    val files: List<MailFile> = emptyList(),
)

/** A file that came with a message. */
@Serializable
data class MailFile(
    val name: String = "",
    val bytes: Long = 0,
)

/** A message being written. It goes to no server before the person sends it. */
@Serializable
data class MailDraft(
    val id: String,
    val accountId: String = "",
    val to: List<String> = emptyList(),
    val subject: String = "",
    val text: String = "",
    val inReplyTo: String? = null,
    /** The id of the message it answers. */
    val answers: String? = null,
    /** The bot that wrote it, and the conversation where it did. */
    val agentId: String? = null,
    val conversationId: String? = null,
    val changedAt: Long = 0,
)

/** A message sent that nobody answered yet. */
@Serializable
data class MailAwaited(
    val accountId: String,
    val messageId: String,
    val recipient: String = "",
    val name: String? = null,
    val subject: String = "",
    val sentAt: Long = 0,
)
