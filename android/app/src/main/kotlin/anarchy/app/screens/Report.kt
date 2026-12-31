// Reporting an answer of a bot to who takes care of the server, what they see of the reports, and
// leaving the server for good (web/src/conversation/ReportDialog.svelte and web/src/settings).
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.Confirm
import anarchy.app.ui.Field
import anarchy.app.ui.Say
import anarchy.app.ui.Sheet
import anarchy.app.ui.Submit
import anarchy.app.ui.Switch
import anarchy.app.ui.Title
import anarchy.app.ui.whenOf
import anarchy.shared.contract.AnswerReport
import anarchy.shared.contract.ReportCommands
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.pageWords
import anarchy.shared.state.PageQuestions
import anarchy.shared.state.Question
import anarchy.shared.state.TeamState
import android.content.Intent
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.builtins.serializer

/** Characters the server takes of what is written about an answer. */
private const val NOTE_MOST = 500

/** Whether a report also reaches who makes anarchy. */
private val ONWARD = Question("reportsOnward", "reportsOnward", ReportCommands.onward())

@Composable
internal fun ReportSheet(
    activity: MainActivity,
    conversationId: String,
    messageId: String,
    onClose: () -> Unit,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    var reason by rememberSaveable { mutableStateOf("offensive") }
    var note by rememberSaveable { mutableStateOf("") }
    var sent by rememberSaveable { mutableStateOf(false) }
    var failure by rememberSaveable { mutableStateOf("") }
    var answer by rememberSaveable { mutableStateOf(false) }
    val session = activity.graph.session ?: return
    val state by session.state.collectAsState()
    // Not knowing, the sheet says what it says of a server that sends nothing on.
    val onward = state.readAs(ONWARD.field, Boolean.serializer()) == true
    LaunchedEffect(Unit) { activity.graph.tell { read(ONWARD) } }
    Sheet(pages.report_menu, onClose) {
        if (sent) {
            Say(pages.report_sent, Modifier.semantics { liveRegion = LiveRegionMode.Polite })
            Button(w.close, onClose, Modifier.fillMaxWidth())
            return@Sheet
        }
        Say(if (onward) pages.report_whoOnward else pages.report_who, size = LetterSizes.s13, color = colors.muted)
        Say(pages.report_why)
        Choice(pages.report_reasons.toList(), reason) { reason = it }
        Field(note, { note = it.take(NOTE_MOST) }, pages.report_more, Modifier.testTag("reportNote"), lines = 3)
        if (onward) Switch(pages.report_alsoAnswer, answer) { answer = it }
        Failure(failure)
        Submit(pages.report_send, {
            val report = ReportCommands.report(conversationId, messageId, reason, note.trim(), onward && answer)
            activity.change(report, { failure = it }) { sent = true }
        }, Modifier.testTag("reportSend"))
        Button(w.cancel, onClose, Modifier.fillMaxWidth())
    }
}

/** The answers people reported. Nothing is shown while there is none. */
@Composable
internal fun ReportsCard(
    activity: MainActivity,
    state: TeamState,
) {
    val pages = pageWords()
    val colors = LocalColors.current
    var failure by rememberSaveable { mutableStateOf("") }
    LaunchedEffect(Unit) { activity.graph.tell { read(PageQuestions.answerReports) } }
    val reports = state.readAs("answerReports", ListSerializer(AnswerReport.serializer())).orEmpty()
    if (reports.isEmpty()) return
    Card {
        Title(pages.settingsPage_groups["denuncias"].orEmpty(), size = LetterSizes.s16)
        Failure(failure)
        reports.forEach { report ->
            val headline = pages.report_from(report.bot, report.by.ifEmpty { pages.report_owner })
            val why = listOf(pages.report_reasons[report.reason].orEmpty(), report.note).filter(String::isNotEmpty).joinToString(": ")
            Say(headline, weight = FontWeight.Medium)
            Say("${whenOf(report.at)} · $why", size = LetterSizes.s13, color = colors.muted)
            Say(report.text, size = LetterSizes.s13)
            // Sent on by hand: nothing of it leaves the server by itself.
            Button(pages.report_forward, {
                val written = Intent(Intent.ACTION_SEND).setType("text/plain")
                written.putExtra(Intent.EXTRA_TEXT, "$headline\n\n$why\n\n${report.text}")
                activity.startActivity(Intent.createChooser(written, null))
            }, Modifier.fillMaxWidth())
            Button(pages.report_done, {
                activity.change(ReportCommands.close(report.id), { failure = it }) {
                    activity.graph.tell { read(PageQuestions.answerReports) }
                }
            }, Modifier.fillMaxWidth().testTag("reportDone"))
        }
    }
}

/** Leaving this server for good, with what that takes and what stays. */
@Composable
internal fun AccountCard(activity: MainActivity) {
    val pages = pageWords()
    val colors = LocalColors.current
    var sure by remember { mutableStateOf(false) }
    var failure by rememberSaveable { mutableStateOf("") }
    Card {
        Title(pages.account_erase, size = LetterSizes.s16)
        Say(pages.account_erased, size = LetterSizes.s13, color = colors.muted)
        Say(pages.account_kept, size = LetterSizes.s13, color = colors.muted)
        Failure(failure)
        Button(pages.account_erase, { sure = true }, Modifier.fillMaxWidth().testTag("eraseAccount"))
    }
    if (sure) {
        Confirm(Icons.trash, pages.account_sure, "${pages.account_erased} ${pages.account_kept}", pages.account_erase, {
            // The answer comes on the thread of the link, and leaving is done on the one of the screens.
            activity.change(ReportCommands.eraseAccount(), { failure = it }) { activity.runOnUiThread { leaveServer(activity) } }
        }, { sure = false })
    }
}
