// Reporting an answer of a bot to who takes care of the server, what they see of the reports, and
// taking oneself out of the server. The names are those of `Command` in crates/server/src/wire.rs.
package anarchy.shared.contract

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.put

internal val REPORT_COMMANDS = listOf("reportAnswer", "reportsOnward", "answerReports", "closeAnswerReport", "eraseAccount")

/** `by` is empty when whoever reported has no name, as the owner may not. */
@Serializable
data class AnswerReport(
    val id: Long,
    val at: Long,
    val by: String,
    val bot: String,
    val text: String,
    val reason: String,
    val note: String,
)

object ReportCommands {
    fun report(
        conversationId: String,
        messageId: String,
        reason: String,
        note: String,
        answer: Boolean,
    ) = plain("reportAnswer") {
        put("conversationId", conversationId)
        put("messageId", messageId)
        put("reason", reason)
        put("note", note)
        put("answer", answer)
    }

    /** Whether a report also reaches who makes anarchy. */
    fun onward() = plain("reportsOnward")

    fun reports() = plain("answerReports")

    fun close(id: Long) = plain("closeAnswerReport") { put("id", id) }

    fun eraseAccount() = plain("eraseAccount")
}
