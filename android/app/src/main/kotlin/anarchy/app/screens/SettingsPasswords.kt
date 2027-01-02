// The passwords of sites and the digital certificates the bots may use without seeing them
// (web/src/sites/PasswordsCard.svelte and its dialogs).
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Check
import anarchy.app.ui.Confirm
import anarchy.app.ui.Entry
import anarchy.app.ui.Field
import anarchy.app.ui.IconButton
import anarchy.app.ui.Say
import anarchy.app.ui.Sheet
import anarchy.app.ui.Submit
import anarchy.app.ui.Toggle
import anarchy.app.ui.whenOf
import anarchy.shared.contract.Brought
import anarchy.shared.contract.Certificate
import anarchy.shared.contract.Command
import anarchy.shared.contract.Kept
import anarchy.shared.contract.KeptCommands
import anarchy.shared.contract.MailAccount
import anarchy.shared.contract.PageQuestions
import anarchy.shared.contract.SitePassword
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.generated.PageWords
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.pageWords
import anarchy.shared.state.TeamState
import anarchy.shared.things.isBank
import anarchy.shared.things.passwordsIn
import android.icu.text.ListFormatter
import android.net.Uri
import android.text.format.DateFormat
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import kotlinx.serialization.builtins.ListSerializer
import java.util.Base64
import java.util.Date
import java.util.Locale
import java.util.UUID

/** A site has no kind, so the rows only take turns. */
private val TONES = listOf("yellow", "blue", "violet")

/** As the server takes it, so that a file far beyond is not even sent. */
private const val LARGEST_CERTIFICATE = 64 * 1024
private const val LARGEST_LIST = 4 * 1024 * 1024

/** What stands for a key that is kept, which the server never sends back. */
private val KEPT_KEY = "•".repeat(16)

private fun shortSite(site: String) = site.removePrefix("https://")

/** What the file holds, up to one byte over `most`, so that one too large is known. Nothing where it cannot be read. */
private fun MainActivity.bytesOf(
    uri: Uri,
    most: Int,
): ByteArray? =
    runCatching {
        contentResolver.openInputStream(uri)?.use { from ->
            val all = java.io.ByteArrayOutputStream()
            val piece = ByteArray(DEFAULT_BUFFER_SIZE)
            while (all.size() <= most) {
                val read = from.read(piece)
                if (read < 0) break
                all.write(piece, 0, read)
            }
            all.toByteArray()
        }
    }.getOrNull()

@Composable
private fun botNames(
    state: TeamState,
    ids: List<String>,
): String {
    val language = LocalWords.current.language
    val named = state.bots.filter { it.id in ids }.map { it.name }
    return ListFormatter.getInstance(Locale.forLanguageTag(language)).format(named)
}

/** Something about to be forgotten, asked about first. */
private class Forgetting(
    val title: String,
    val text: String,
    val command: Command,
)

@Composable
internal fun PasswordsCard(
    activity: MainActivity,
    state: TeamState,
) {
    val pages = pageWords()
    val held = told(activity, KeptCommands.forPages(), "kept", Kept.serializer())
    val keeping = keeping(activity, held)
    // Empty: nothing open; `new`: one more; an id: that one is changed.
    var editing by remember { mutableStateOf("") }
    var certificate by remember { mutableStateOf("") }
    var forgetting by remember { mutableStateOf<Forgetting?>(null) }
    var found by remember { mutableStateOf<List<Brought>?>(null) }
    var unreadable by remember { mutableStateOf(false) }
    val list =
        rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
            if (uri == null) return@rememberLauncherForActivityResult
            // The file is read here: only what the person chooses is sent.
            val bytes = activity.bytesOf(uri, LARGEST_LIST)?.takeIf { it.size <= LARGEST_LIST }
            found = bytes?.let { passwordsIn(it.decodeToString()) }
            unreadable = found == null
        }

    TitledCard(Icons.lock, "yellow", pages.settingsPage_groups["senhas"].orEmpty(), {
        if (held.value != null) IconButton(Icons.plus, pages.sites_add, { editing = "new" }, size = 44.dp, fill = LocalColors.current.field)
    }) {
        val kept = held.value ?: return@TitledCard
        Failure(keeping.failure)
        if (unreadable) Failure(pages.sites_unreadable)
        kept.sites.forEachIndexed { at, one ->
            val name = shortSite(one.site)
            KeptRow(Icons.globe, TONES[at % TONES.size], name, passwordDetail(pages, state, one), { editing = one.id }) {
                KeptMenu(name, { editing = one.id }) {
                    forgetting =
                        Forgetting(pages.sites_forgetTitle(name), pages.sites_forgetText, KeptCommands.removeSitePassword(one.id))
                }
            }
        }
        kept.certificates.forEach { one ->
            KeptRow(Icons.shield, "green", one.name, certificateDetail(pages, state, one), { certificate = one.id }) {
                KeptMenu(one.name, { certificate = one.id }) {
                    val title = pages.sites_certificate_forgetTitle(one.name)
                    forgetting = Forgetting(title, pages.sites_certificate_forgetText, KeptCommands.removeCertificate(one.id))
                }
            }
        }
        Button(pages.sites_certificate_add, { certificate = "new" }, Modifier.fillMaxWidth())
        Button(pages.sites_bring, { list.launch(arrayOf("text/*", "application/csv")) }, Modifier.fillMaxWidth())
        Say(pages.sites_safe, size = LetterSizes.s13, color = LocalColors.current.muted)

        if (editing.isNotEmpty()) {
            PasswordSheet(activity, state, keeping, kept.sites.find { it.id == editing }) { editing = "" }
        }
        if (certificate.isNotEmpty()) {
            CertificateSheet(activity, state, keeping, kept.certificates.find { it.id == certificate }) { certificate = "" }
        }
        found?.let { all -> ImportPasswordsSheet(activity, keeping, all) { found = null } }
        forgetting?.let { one ->
            Confirm(Icons.trash, one.title, one.text, pages.sites_forget, { keeping.change(one.command) }, { forgetting = null })
        }
    }
}

@Composable
private fun passwordDetail(
    pages: PageWords,
    state: TeamState,
    one: SitePassword,
): String {
    val users = botNames(state, one.agentIds)
    val use = if (users.isEmpty()) pages.sites_unused else pages.sites_usedBy(users)
    val what = listOf(one.user, if (one.hasKey) pages.sites_keptCode else "").filter { it.isNotEmpty() }
    val first = (what + use).joinToString(", ")
    val used = one.used ?: return first
    val last = listOfNotNull(pages.sites_lastUsed(whenOf(used.at)), used.bot, used.conversation).joinToString(" · ")
    return "$first\n$last"
}

@Composable
private fun certificateDetail(
    pages: PageWords,
    state: TeamState,
    one: Certificate,
): String {
    val context = LocalContext.current
    val day = { at: Long -> DateFormat.getDateFormat(context).format(Date(at)) }
    val kind = mapOf("person" to "e-CPF", "company" to "e-CNPJ")[one.holder].orEmpty()
    val who = listOf(kind, one.number).filter { it.isNotEmpty() }.joinToString(" ")
    val until = day(one.until)
    val valid =
        if (one.until < System.currentTimeMillis()) {
            pages.sites_certificate_expired(until)
        } else {
            pages.sites_certificate_validUntil(until)
        }
    val users = botNames(state, one.agentIds)
    val use = if (users.isEmpty()) pages.sites_certificate_unused else pages.sites_certificate_usedBy(users)
    val first = listOf(who, valid, use).filter { it.isNotEmpty() }.joinToString(" · ")
    val used = one.used ?: return first
    return "$first\n${pages.sites_certificate_lastUse(shortSite(used.site.orEmpty()), day(used.at))}"
}

@Composable
private fun PasswordSheet(
    activity: MainActivity,
    state: TeamState,
    keeping: Keeping,
    one: SitePassword?,
    onClose: () -> Unit,
) {
    val pages = pageWords()
    val colors = LocalColors.current
    var site by remember { mutableStateOf(one?.let { shortSite(it.site) }.orEmpty()) }
    var user by remember { mutableStateOf(one?.user.orEmpty()) }
    // Lives only while the sheet is open.
    var password by remember { mutableStateOf("") }
    var agentIds by remember { mutableStateOf(one?.agentIds.orEmpty()) }
    // Left as it came, the key stays; written over, it is changed; emptied, it is taken away.
    val keptKey = if (one?.hasKey == true) KEPT_KEY else ""
    var codeKey by remember { mutableStateOf(keptKey) }
    var byMail by remember { mutableStateOf(one?.byMail ?: false) }
    var askEach by remember { mutableStateOf(one?.askEach ?: false) }
    LaunchedEffect(Unit) { activity.graph.tell { read(PageQuestions.mailAccounts) } }
    // Nothing until the server says whether the person has a mailbox here.
    val mailbox = state.readAs("mailAccounts", ListSerializer(MailAccount.serializer()))?.isNotEmpty()

    fun save() {
        val typed = codeKey.replace("•", "")
        val key = typed.takeIf { codeKey != keptKey && (codeKey.isEmpty() || typed.isNotEmpty()) }
        val id = one?.id ?: UUID.randomUUID().toString()
        val kept = password.ifEmpty { null }
        keeping.change(KeptCommands.putSitePassword(id, site.trim(), user, kept, agentIds, key, byMail, askEach)) { onClose() }
    }

    Secret(activity)
    Sheet(if (one == null) pages.sites_add else pages.sites_change, onClose) {
        Failure(keeping.failure)
        Labelled(pages.sites_site, site, { site = it }, keyboard = KeyboardType.Uri)
        Labelled(pages.sites_user, user, { user = it }, keyboard = KeyboardType.Email)
        Labelled(pages.sites_password, password, { password = it }, if (one == null) "" else pages.keepEmpty, KeyboardType.Password, true)
        Labelled(pages.sites_codeKey, codeKey, { codeKey = it }, pages.sites_codeKeyEmpty, KeyboardType.Password, true)
        Say(pages.sites_codeKeyHelp, size = LetterSizes.s13, color = colors.muted)
        val mailHelp = if (mailbox == false) pages.sites_noMailbox else pages.sites_byMailHelp
        Entry(pages.sites_byMail, mailHelp) { Toggle(pages.sites_byMail, byMail, mailbox == true || byMail) { byMail = it } }
        Entry(pages.sites_askEach, pages.sites_askEachHelp) { Toggle(pages.sites_askEach, askEach, true) { askEach = it } }
        WhoMayUse(pages.sites_who, state, agentIds) { agentIds = it }
        val ready = site.isNotBlank() && (one != null || password.isNotEmpty())
        Submit(pages.sites_keepIt, ::save, enabled = ready && !keeping.busy)
    }
}

/** Without a certificate, sends a new file; with one, only who may use it changes. */
@Composable
private fun CertificateSheet(
    activity: MainActivity,
    state: TeamState,
    keeping: Keeping,
    one: Certificate?,
    onClose: () -> Unit,
) {
    val pages = pageWords()
    var file by remember { mutableStateOf<ByteArray?>(null) }
    var picked by remember { mutableStateOf("") }
    var password by remember { mutableStateOf("") }
    var agentIds by remember { mutableStateOf(one?.agentIds.orEmpty()) }
    var problem by remember { mutableStateOf("") }
    val chooser =
        rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
            if (uri == null) return@rememberLauncherForActivityResult
            file = activity.bytesOf(uri, LARGEST_CERTIFICATE)
            picked = fileOf(activity.contentResolver, uri).first
            problem = if (file == null) "unreadable" else ""
        }
    val said =
        mapOf(
            "tooBig" to pages.sites_certificate_problems_tooBig,
            "wrongPassword" to pages.sites_certificate_problems_wrongPassword,
            "noKey" to pages.sites_certificate_problems_noKey,
            "protection" to pages.sites_certificate_problems_protection,
            "unreadable" to pages.sites_certificate_problems_unreadable,
            "expired" to pages.sites_certificate_problems_expired,
        )

    fun save() {
        val bytes = file
        problem = if (bytes != null && bytes.size > LARGEST_CERTIFICATE) "tooBig" else ""
        if (problem.isNotEmpty()) return
        val id = one?.id ?: UUID.randomUUID().toString()
        val sent = bytes?.let { Base64.getEncoder().encodeToString(it) }
        keeping.change(KeptCommands.putCertificate(id, sent, password.takeIf { bytes != null }, agentIds)) { after ->
            problem = after.certificateProblem.orEmpty()
            if (problem.isEmpty()) onClose()
        }
    }

    Secret(activity)
    Sheet(if (one == null) pages.sites_certificate_title else pages.sites_certificate_change, onClose) {
        Failure(keeping.failure)
        Failure(said[problem] ?: "")
        if (one == null) {
            Button(picked.ifEmpty { pages.sites_certificate_file }, { chooser.launch(arrayOf("*/*")) }, Modifier.fillMaxWidth())
            if (picked.isEmpty()) Say(pages.sites_certificate_noFile, size = LetterSizes.s13, color = LocalColors.current.muted)
            Labelled(pages.sites_certificate_password, password, { password = it }, keyboard = KeyboardType.Password, hidden = true)
        }
        WhoMayUse(pages.sites_who, state, agentIds) { agentIds = it }
        Submit(pages.sites_keepIt, ::save, enabled = (one != null || file != null) && !keeping.busy)
    }
}

/** The passwords read from the file, to be chosen. A browser may hand over thousands. */
@Composable
private fun ImportPasswordsSheet(
    activity: MainActivity,
    keeping: Keeping,
    found: List<Brought>,
    onClose: () -> Unit,
) {
    val pages = pageWords()
    val colors = LocalColors.current
    var chosen by remember { mutableStateOf(found.filterNot { isBank(it.site) }.toSet()) }
    var search by remember { mutableStateOf("") }
    val shown =
        remember(search) {
            val words = search.trim().lowercase()
            if (words.isEmpty()) found else found.filter { "${it.site} ${it.user}".lowercase().contains(words) }
        }
    Secret(activity)
    Sheet(pages.sites_which, onClose) {
        Failure(keeping.failure)
        Field(search, { search = it }, pages.sites_searchAll(found.size), leading = Icons.search)
        LazyColumn(Modifier.fillMaxWidth().heightIn(max = 320.dp)) {
            items(shown, key = { "${it.site}\n${it.user}" }) { one ->
                Check(one.site, one in chosen, if (isBank(one.site)) pages.sites_bank else one.user) { on ->
                    chosen = if (on) chosen + one else chosen - one
                }
            }
        }
        Say(pages.sites_onlyChosen, size = LetterSizes.s13, color = colors.muted)
        Submit(
            pages.sites_bringSome(chosen.size),
            { keeping.change(KeptCommands.importSitePasswords(chosen.toList())) { onClose() } },
            enabled = chosen.isNotEmpty() && !keeping.busy,
        )
    }
}
