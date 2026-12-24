// What the page of people has besides one invitation (web/src/people): a link for several, sending a
// link by e-mail, and the roles with a name.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.Field
import anarchy.app.ui.IconButton
import anarchy.app.ui.Look
import anarchy.app.ui.Pick
import anarchy.app.ui.Say
import anarchy.app.ui.Segmented
import anarchy.app.ui.Sheet
import anarchy.app.ui.Submit
import anarchy.app.ui.Switch
import anarchy.app.ui.Title
import anarchy.app.ui.dayPicker
import anarchy.app.ui.shortDay
import anarchy.shared.contract.Command
import anarchy.shared.contract.Commands
import anarchy.shared.contract.MailAccount
import anarchy.shared.contract.NamedRole
import anarchy.shared.contract.PageCommands
import anarchy.shared.contract.People
import anarchy.shared.contract.SettingsCommands
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.generated.Words
import anarchy.shared.look.BotFace
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.shared.look.pageWords
import anarchy.shared.state.PageQuestions
import anarchy.shared.state.TeamState
import anarchy.shared.state.newId
import android.content.ClipData
import android.content.ClipboardManager
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.longOrNull
import kotlinx.serialization.json.put
import java.time.LocalDate
import java.time.LocalTime
import java.time.ZoneId

private const val ROLE_NAME_MOST = 40
private const val FEWEST_PLACES = 2
private const val MOST_PLACES = 50

/** The server takes a link that ends within ninety days. */
private const val DEFAULT_DAYS = 7L

private val ADDRESS = Regex("\\S+@\\S+")

/** The roles an invitation gives: neither the administrator nor one with a name. */
internal fun levels(w: Words): List<Pair<String, String>> = listOf("member", "viewer").map { it to w.people_roles[it].orEmpty() }

/** A button that copies a link and says it did. */
@Composable
internal fun CopyLink(
    activity: MainActivity,
    link: String,
    label: String,
) {
    val w = LocalWords.current
    var copied by remember(link) { mutableStateOf(false) }
    Button(if (copied) w.copied else label, {
        activity.getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText(label, link))
        copied = true
    }, Modifier.fillMaxWidth())
}

/** What goes with a link just made: it is sent from here when there is where to send it from. */
@Composable
internal fun InviteMail(
    activity: MainActivity,
    state: TeamState,
    address: String,
    link: String,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    val written = ADDRESS.matches(address)
    var sent by remember(link) { mutableStateOf(false) }
    var busy by remember { mutableStateOf(false) }
    var failed by remember(link) { mutableStateOf("") }
    LaunchedEffect(link) { if (written) activity.graph.tell { read(PageQuestions.mailAccounts) } }
    val account = state.readAs("mailAccounts", ListSerializer(MailAccount.serializer()))?.firstOrNull()

    fun send(from: String) {
        busy = true
        failed = ""
        val draft =
            buildJsonObject {
                put("account", from)
                put("to", JsonArray(listOf(JsonPrimitive(address))))
                put("subject", pages.people_mailSubject)
                put(
                    "text",
                    pages.people_mailText(
                        state.workspace
                            ?.me
                            ?.name
                            .orEmpty(),
                        link,
                    ),
                )
            }
        activity.graph.tell {
            askOnce(PageCommands.putMailDraft(draft)) { answer ->
                val kept = answer.body["mailDraft"] as? JsonObject
                val id = kept?.let(::draftId)
                val changedAt = (kept?.get("changedAt") as? JsonPrimitive)?.longOrNull
                if (id == null || changedAt == null) {
                    busy = false
                    failed = w.refusal[answer.reason] ?: answer.error.orEmpty()
                } else {
                    askOnce(Commands.sendMailDraft(id, changedAt, null)) { gone ->
                        busy = false
                        if (gone.error == null) sent = true else failed = w.refusal[gone.reason] ?: gone.error.orEmpty()
                    }
                }
            }
        }
    }

    Failure(failed)
    when {
        sent -> Say(pages.people_sentTo(address), size = LetterSizes.s13, color = colors.muted)
        written && account != null -> Button(pages.people_sendByMail, { send(account.id) }, enabled = !busy)
        else -> Say(pages.people_send, size = LetterSizes.s13, color = colors.muted)
    }
}

/** A link for that many people, which ends on a day. */
@Composable
internal fun SeveralInvite(
    activity: MainActivity,
    report: People,
    change: (Command, (String) -> Unit) -> Unit,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    var places by rememberSaveable { mutableStateOf("5") }
    var day by rememberSaveable { mutableStateOf(LocalDate.now().plusDays(DEFAULT_DAYS).toString()) }
    var role by rememberSaveable { mutableStateOf("viewer") }
    // Told once: only the hash of it is kept. `before` tells its invitation from the ones there were.
    var made by remember { mutableStateOf("") }
    var before by remember { mutableStateOf(emptySet<String>()) }
    val count = places.toIntOrNull()?.takeIf { it in FEWEST_PLACES..MOST_PLACES }
    Say(pages.people_places, weight = FontWeight.Medium)
    Field(places, { places = it }, pages.people_places, keyboard = KeyboardType.Number)
    Say(pages.people_until, weight = FontWeight.Medium)
    Button(w.shortDay(LocalDate.parse(day)), dayPicker(day) { day = it }, Modifier.fillMaxWidth())
    Say(pages.people_enterAs, weight = FontWeight.Medium)
    Pick(pages.people_enterAs, levels(w), role) { role = it }
    Say(pages.people_severalHelp, size = LetterSizes.s13, color = colors.muted)
    if (made.isEmpty()) {
        Submit(pages.people_createLink, {
            val ends =
                LocalDate
                    .parse(day)
                    .atTime(LocalTime.of(23, 59, 59))
                    .atZone(ZoneId.systemDefault())
                    .toInstant()
                    .toEpochMilli()
            before = report.invitations.map { it.id }.toSet()
            change(SettingsCommands.invite("", role, count, ends)) { made = it }
        }, enabled = count != null)
    } else {
        Say(made, size = LetterSizes.s13)
        CopyLink(activity, made, pages.people_copy)
        report.invitations.firstOrNull { it.id !in before }?.let { one ->
            Button(pages.people_turnOff, {
                change(SettingsCommands.removeInvite(one.id)) {}
                made = ""
            }, Modifier.fillMaxWidth(), Look.Danger)
        }
    }
}

/** The roles with a name. The administrator's comes with the program. */
@Composable
internal fun NamedRoles(
    state: TeamState,
    report: People,
    change: (Command, (String) -> Unit) -> Unit,
) {
    val w = LocalWords.current
    val pages = pageWords()
    // The id of the role looked at; `admin` for the one of the program, empty for a new one.
    var open by rememberSaveable { mutableStateOf<String?>(null) }
    Card(radius = 24.dp, padding = 20.dp, spacing = 8.dp) {
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
            Tile(Icons.contact, "blue")
            Title(pages.namedRoles_title, Modifier.weight(1f), LetterSizes.s16)
            IconButton(Icons.plus, pages.namedRoles_add, { open = "" }, size = 44.dp, fill = LocalColors.current.field)
        }
        RoleRow(Icons.shield, "blue", w.people_roles["admin"].orEmpty(), pages.namedRoles_cares) { open = "admin" }
        report.roles.forEach { role ->
            val detail =
                when (role.role) {
                    "admin" -> pages.namedRoles_cares
                    "viewer" -> pages.namedRoles_watches
                    else -> pages.namedRoles_talks(role.bots?.size ?: -1, role.answers)
                }
            RoleRow(Icons.smile, "pink", role.name, detail) { open = role.id }
        }
    }
    open?.let { id ->
        RoleSheet(state, report, id, change) { open = null }
    }
}

@Composable
private fun RoleRow(
    art: anarchy.shared.generated.Art,
    tone: String,
    name: String,
    detail: String,
    choose: () -> Unit,
) {
    val colors = LocalColors.current
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = 60.dp)
            .clip(RoundedCornerShape(16.dp))
            .background(colors.field)
            .clickable(role = Role.Button, onClick = choose)
            .padding(horizontal = 14.dp, vertical = 10.dp),
        Arrangement.spacedBy(12.dp),
        Alignment.CenterVertically,
    ) {
        Tile(art, tone)
        Column(Modifier.weight(1f)) {
            Say(name, weight = FontWeight.SemiBold, lines = 1)
            Say(detail, size = LetterSizes.s13, color = colors.muted)
        }
        Icon(Icons.chevronRight, colors.muted, size = 18.dp)
    }
}

@Composable
private fun RoleSheet(
    state: TeamState,
    report: People,
    id: String,
    change: (Command, (String) -> Unit) -> Unit,
    onClose: () -> Unit,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    val builtIn = id == "admin"
    val role = report.roles.find { it.id == id }
    var name by rememberSaveable(id) { mutableStateOf(role?.name.orEmpty()) }
    var level by rememberSaveable(id) { mutableStateOf(role?.role ?: "member") }
    var answers by rememberSaveable(id) { mutableStateOf(role?.answers ?: true) }
    var every by rememberSaveable(id) { mutableStateOf(role?.bots == null) }
    var chosen by rememberSaveable(id) { mutableStateOf(role?.bots.orEmpty().joinToString(",")) }
    val bots = chosen.split(',').filter { it.isNotEmpty() }
    val holders =
        report.people.filter { if (builtIn) it.role == "admin" && it.roleId == null else role != null && it.roleId == role.id }
    val who: @Composable () -> Unit = {
        Say(pages.namedRoles_who, weight = FontWeight.Medium)
        val names = holders.joinToString(", ") { it.name }.ifEmpty { pages.namedRoles_nobody }
        Say(names, size = LetterSizes.s13, color = colors.muted)
    }
    val title = if (builtIn) w.people_roles["admin"].orEmpty() else role?.name ?: pages.namedRoles_newTitle
    Sheet(title, onClose) {
        if (builtIn) {
            Say(pages.namedRoles_cares)
            who()
            return@Sheet
        }
        Say(pages.namedRoles_name, weight = FontWeight.Medium)
        Field(name, { name = it.take(ROLE_NAME_MOST) }, pages.namedRoles_name)
        Say(pages.namedRoles_level, weight = FontWeight.Medium)
        val given = listOf("viewer", "member", "admin").map { it to w.people_roles[it].orEmpty() }
        Segmented(pages.namedRoles_level, given, level, { level = it })
        if (level != "viewer") Switch(pages.namedRoles_answers, answers) { answers = it }
        if (level == "member") {
            Switch(pages.namedRoles_allBots, every) { every = it }
            if (!every) {
                Say(pages.namedRoles_bots, size = LetterSizes.s13, color = colors.muted)
                state.bots.forEach { bot ->
                    Switch(bot.name, bot.id in bots, lead = { BotFace(bot.shape, colors.named(bot.color), size = 32.dp) }) {
                        chosen = (if (it) bots + bot.id else bots - bot.id).joinToString(",")
                    }
                }
            }
        }
        if (role != null) {
            who()
            if (holders.isNotEmpty()) Say(pages.namedRoles_held, size = LetterSizes.s13, color = colors.muted)
        }
        Submit(w.form_save, {
            val named =
                NamedRole(
                    role?.id ?: newId(),
                    name.trim(),
                    level,
                    level != "viewer" && answers,
                    bots.takeIf { level == "member" && !every },
                )
            change(SettingsCommands.putRole(named)) {}
            onClose()
        }, enabled = name.isNotBlank())
        if (role != null && holders.isEmpty()) {
            Button(pages.namedRoles_remove, {
                change(SettingsCommands.removeRole(role.id)) {}
                onClose()
            }, Modifier.fillMaxWidth(), Look.Danger)
        }
    }
}
