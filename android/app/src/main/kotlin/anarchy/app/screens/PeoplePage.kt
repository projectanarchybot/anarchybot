// Who is let in: inviting one person or several, the role of each, taking somebody out and the roles
// with a name (web/src/people).
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.Choice
import anarchy.app.ui.Confirm
import anarchy.app.ui.Field
import anarchy.app.ui.IconButton
import anarchy.app.ui.Look
import anarchy.app.ui.Menu
import anarchy.app.ui.NameSheet
import anarchy.app.ui.Pick
import anarchy.app.ui.Say
import anarchy.app.ui.Segmented
import anarchy.app.ui.Tag
import anarchy.app.ui.Title
import anarchy.app.ui.whenOf
import anarchy.shared.contract.Command
import anarchy.shared.contract.People
import anarchy.shared.contract.Person
import anarchy.shared.contract.SettingsCommands
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.inkOf
import anarchy.shared.look.pageWords
import anarchy.shared.look.soft
import anarchy.shared.state.PageQuestions
import anarchy.shared.state.TeamState
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp

private const val NAME_MOST = 80

@Composable
fun PeopleScreen(
    activity: MainActivity,
    state: TeamState,
    way: Way,
) {
    val pages = pageWords()
    var link by remember { mutableStateOf("") }
    // What was typed about whom the link was made for, which may be where to write to them.
    var invitedAs by rememberSaveable { mutableStateOf("") }
    var several by rememberSaveable { mutableStateOf(false) }
    var failure by rememberSaveable { mutableStateOf("") }
    // A link lets whoever has it in.
    Secret(activity)

    fun ask() = activity.graph.tell { read(PageQuestions.people) }
    LaunchedEffect(state.workspace?.people) { ask() }

    fun change(
        command: Command,
        done: (String) -> Unit = {},
    ) {
        failure = ""
        activity.change(command, { failure = it }) {
            done(it)
            ask()
        }
    }

    val report = state.readAs("people", People.serializer())
    Section(pages.settingsPage_groups["pessoas"].orEmpty(), way, state) {
        Listing(activity, state, "peoplePage", 14) {
            item { Failure(failure) }
            // Who takes care of nobody is told of nobody: only what they divide.
            if (!state.manages) {
                item { SharingCard(activity, state) }
                return@Listing
            }
            if (report == null) {
                item { Say(pages.settingsPage_loading, color = LocalColors.current.muted) }
                return@Listing
            }
            item {
                Card(radius = 24.dp, padding = 20.dp) {
                    Title(pages.people_invite, size = LetterSizes.s16)
                    val ways = listOf(false to pages.people_one, true to pages.people_several)
                    Segmented(pages.people_howMany, ways, several, { several = it })
                    if (several) {
                        SeveralInvite(activity, report, ::change)
                    } else {
                        Invite(activity, state, invitedAs, link) { name, role ->
                            invitedAs = name
                            change(SettingsCommands.invite(name, role)) { link = it }
                        }
                    }
                    val colors = LocalColors.current
                    if (!report.public && (several || link.isNotEmpty())) {
                        Say(pages.people_onlyHere, size = LetterSizes.s13, color = colors.orangeInk)
                    }
                    Say(pages.people_trust, size = LetterSizes.s13, color = colors.muted)
                }
            }
            item {
                WithAccess(activity, report, ::change) { link = it }
            }
            if (report.people.size > 1) item { SharingCard(activity, state) }
            item { NamedRoles(state, report, ::change) }
            item { RolesCard() }
        }
    }
}

/** Everybody who is in and every invitation still open, in one card with a line between them. */
@Composable
private fun WithAccess(
    activity: MainActivity,
    report: People,
    change: (Command, (String) -> Unit) -> Unit,
    linked: (String) -> Unit,
) {
    val pages = pageWords()
    val colors = LocalColors.current
    Card(radius = 24.dp, padding = 20.dp, spacing = 0.dp) {
        Row(Modifier.fillMaxWidth().padding(bottom = 12.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
            Title(pages.people_withAccess, Modifier.weight(1f), LetterSizes.s16)
            Say(pages.people_count(report.people.size), size = LetterSizes.s13, color = colors.muted)
        }
        report.people.forEachIndexed { at, person ->
            Divider()
            PersonRow(activity, report, person, at, change)
        }
        report.invitations.forEachIndexed { at, invitation ->
            val name = invitation.label.ifEmpty { pages.people_severalLink }
            val days = ((invitation.endsAt - System.currentTimeMillis()) / DAY_MS).toInt().coerceAtLeast(0)
            val several = invitation.places > 1
            val used = invitation.used.toString()
            val entered = if (several) "${pages.people_entered(used, invitation.places.toString())} · " else ""
            Divider()
            PersonLine(name, entered + pages.people_ends(days), report.people.size + at) {
                IconButton(
                    Icons.link,
                    pages.people_copyLink,
                    { change(SettingsCommands.inviteLink(invitation.id), linked) },
                    size = 44.dp,
                )
                IconButton(
                    Icons.x,
                    if (several) pages.people_turnOff else pages.people_cancelInvite(name),
                    { change(SettingsCommands.removeInvite(invitation.id)) {} },
                    size = 44.dp,
                )
            }
        }
    }
}

@Composable
private fun Divider() = Box(Modifier.fillMaxWidth().height(1.dp).background(LocalColors.current.line))

/** A line of who has access: what is done with it goes under the name once the letters are large. */
@Composable
private fun PersonLine(
    name: String,
    detail: String,
    tone: Int,
    actions: @Composable () -> Unit,
) {
    val large = LocalDensity.current.fontScale > LARGE_LETTERS
    val said: @Composable (Modifier) -> Unit = { modifier ->
        Row(modifier, Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
            Initial(name, tone)
            Column(Modifier.weight(1f)) {
                Say(name, weight = FontWeight.Medium, lines = 2)
                Say(detail, size = LetterSizes.s13, color = LocalColors.current.muted)
            }
        }
    }
    val row = Modifier.fillMaxWidth().heightIn(min = 72.dp).padding(vertical = 10.dp)
    if (large) {
        Column(row, Arrangement.spacedBy(8.dp), Alignment.End) {
            said(Modifier.fillMaxWidth())
            Row(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalAlignment = Alignment.CenterVertically) { actions() }
        }
    } else {
        Row(row, Arrangement.spacedBy(4.dp), Alignment.CenterVertically) {
            said(Modifier.weight(1f))
            actions()
        }
    }
}

private const val LARGE_LETTERS = 1.3f

private const val DAY_MS = 86_400_000L

/** The form of one invitation, and the link made last, which is told once. */
@Composable
private fun Invite(
    activity: MainActivity,
    state: TeamState,
    invitedAs: String,
    link: String,
    invite: (name: String, role: String) -> Unit,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    var name by rememberSaveable { mutableStateOf("") }
    var role by rememberSaveable { mutableStateOf("member") }
    // Side by side while they fit, as the web breaks them.
    FlowRow(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp), Arrangement.spacedBy(8.dp)) {
        Field(
            name,
            { name = it.take(NAME_MOST) },
            pages.people_who,
            Modifier.weight(1f).widthIn(min = 180.dp).testTag("inviteName"),
            boxed = true,
        )
        Pick(pages.people_role, levels(w), role, Modifier.width(150.dp)) { role = it }
        Button(
            pages.people_create,
            {
                invite(name.trim(), role)
                name = ""
            },
            Modifier.testTag("inviteCreate"),
            Look.Strong,
            enabled = name.isNotBlank(),
            height = 48.dp,
        )
    }
    Say(pages.people_lasts, size = LetterSizes.s13, color = colors.muted)
    if (link.isNotEmpty()) {
        Say(link, Modifier.testTag("inviteLink"), size = LetterSizes.s13)
        CopyLink(activity, link, pages.people_copyLink)
        InviteMail(activity, state, invitedAs, link)
    }
}

/** The first letter of a name on a soft circle: `tone` picks the tint, so that neighbours differ. */
@Composable
internal fun Initial(
    name: String,
    tone: Int,
) {
    val colors = LocalColors.current
    val tint = TONES[tone % TONES.size]
    Box(Modifier.size(40.dp).background(colors.soft(tint), CircleShape).clearAndSetSemantics {}, Alignment.Center) {
        Say(name.take(1).uppercase(), color = colors.inkOf(tint), weight = FontWeight.SemiBold)
    }
}

private val TONES = listOf("blue", "violet", "green", "orange")

@Composable
private fun PersonRow(
    activity: MainActivity,
    report: People,
    person: Person,
    tone: Int,
    change: (Command, (String) -> Unit) -> Unit,
) {
    val w = LocalWords.current
    val pages = pageWords()
    var menu by rememberSaveable { mutableStateOf(false) }
    var removing by rememberSaveable { mutableStateOf(false) }
    var renaming by rememberSaveable { mutableStateOf(false) }
    val you = person.id == report.you
    val name = person.name.ifEmpty { if (you) w.you else w.owner }
    val detail =
        person.seenAt?.let { whenOf(it) }
            ?: person.at?.let(pages::people_hereAt)
            ?: pages.people_here
    PersonLine(name, detail, tone) {
        when (person.role) {
            "owner" -> {
                Tag(w.people_roles["owner"].orEmpty())
                if (you) IconButton(Icons.pencil, pages.people_rename, { renaming = true }, size = 44.dp)
            }

            // Let in to one group: the role of one is not changed, only taken out.
            "guest" -> Tag(w.people_roles["guest"].orEmpty())

            else -> {
                val given =
                    listOf("admin", "member", "viewer").map { it to w.people_roles[it].orEmpty() } +
                        report.roles.map { "role:${it.id}" to it.name }
                val chosen = person.roleId?.let { "role:$it" } ?: person.role
                Pick(pages.people_roleOf(name), given, chosen, Modifier.width(150.dp)) { picked ->
                    val named = report.roles.find { "role:${it.id}" == picked }
                    change(SettingsCommands.setRole(person.id, named?.role ?: picked, named?.id)) {}
                }
            }
        }
        if (person.role != "owner") IconButton(Icons.ellipsis, pages.people_more(name), { menu = true }, size = 44.dp)
    }
    if (menu) {
        Menu(pages.people_more(name), listOf(Choice(pages.people_remove, danger = true) { removing = true }), { menu = false })
    }
    if (removing) {
        Confirm(Icons.trash, pages.people_removeTitle(name), pages.people_removeText, pages.people_remove, {
            removing = false
            change(SettingsCommands.removePerson(person.id)) {}
        }, { removing = false })
    }
    if (renaming) {
        NameSheet(pages.people_rename, person.name, { renaming = false }) { typed ->
            change(SettingsCommands.rename(typed)) {}
        }
    }
}
