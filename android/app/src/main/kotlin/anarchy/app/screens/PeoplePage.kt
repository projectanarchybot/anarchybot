// Who is let in: inviting one person or several, the role of each, taking somebody out and the roles
// with a name (web/src/people).
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.Confirm
import anarchy.app.ui.Field
import anarchy.app.ui.IconButton
import anarchy.app.ui.NameSheet
import anarchy.app.ui.Pick
import anarchy.app.ui.Say
import anarchy.app.ui.Segmented
import anarchy.app.ui.Submit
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
import anarchy.shared.look.pageWords
import anarchy.shared.state.PageQuestions
import anarchy.shared.state.TeamState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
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
        Listing(activity, state, "peoplePage", 12) {
            item { Failure(failure) }
            if (report == null) {
                item { Say(pages.settingsPage_loading, color = LocalColors.current.muted) }
                return@Listing
            }
            item {
                Card {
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
            item { Heading("${pages.people_withAccess} · ${pages.people_count(report.people.size)}") }
            items(report.people, key = { it.id }) { person -> PersonCard(activity, report, person, ::change) }
            items(report.invitations, key = { it.id }) { invitation ->
                val colors = LocalColors.current
                val name = invitation.label.ifEmpty { pages.people_severalLink }
                val days = ((invitation.endsAt - System.currentTimeMillis()) / DAY_MS).toInt().coerceAtLeast(0)
                Card {
                    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
                        Column(Modifier.weight(1f)) {
                            Say(name, weight = FontWeight.Medium, lines = 1)
                            val ends = pages.people_ends(days)
                            val several = invitation.places > 1
                            val used = invitation.used.toString()
                            val entered = if (several) "${pages.people_entered(used, invitation.places.toString())} · " else ""
                            Say(entered + ends, size = LetterSizes.s13, color = colors.muted)
                        }
                        IconButton(
                            Icons.x,
                            if (invitation.places > 1) pages.people_turnOff else pages.people_cancelInvite(name),
                            { change(SettingsCommands.removeInvite(invitation.id)) },
                            size = 44.dp,
                        )
                    }
                    Button(
                        pages.people_copyLink,
                        { change(SettingsCommands.inviteLink(invitation.id)) { link = it } },
                        Modifier.fillMaxWidth(),
                    )
                }
            }
            item { NamedRoles(state, report, ::change) }
        }
    }
}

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
    Field(name, { name = it.take(NAME_MOST) }, pages.people_who, Modifier.testTag("inviteName"))
    Pick(pages.people_role, levels(w), role) { role = it }
    Submit(
        pages.people_create,
        {
            invite(name.trim(), role)
            name = ""
        },
        Modifier.testTag("inviteCreate"),
        enabled = name.isNotBlank(),
    )
    Say(pages.people_lasts, size = LetterSizes.s13, color = colors.muted)
    if (link.isNotEmpty()) {
        Say(link, Modifier.testTag("inviteLink"), size = LetterSizes.s13)
        CopyLink(activity, link, pages.people_copyLink)
        InviteMail(activity, state, invitedAs, link)
    }
}

@Composable
private fun PersonCard(
    activity: MainActivity,
    report: People,
    person: Person,
    change: (Command, (String) -> Unit) -> Unit,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    var removing by rememberSaveable { mutableStateOf(false) }
    var renaming by rememberSaveable { mutableStateOf(false) }
    val you = person.id == report.you
    val name = person.name.ifEmpty { if (you) w.you else w.owner }
    val detail =
        person.seenAt?.let { whenOf(it) }
            ?: person.at?.let(pages::people_hereAt)
            ?: pages.people_here
    Card {
        Column {
            Say(name, weight = FontWeight.Medium, lines = 2)
            Say(detail, size = LetterSizes.s13, color = colors.muted)
        }
        when (person.role) {
            "owner" -> {
                Tag(w.people_roles["owner"].orEmpty())
                if (you) Button(pages.people_rename, { renaming = true }, Modifier.fillMaxWidth())
            }

            // Let in to one group: the role of one is not changed, only taken out.
            "guest" -> Tag(w.people_roles["guest"].orEmpty())

            else -> {
                val given =
                    listOf("admin", "member", "viewer").map { it to w.people_roles[it].orEmpty() } +
                        report.roles.map { "role:${it.id}" to it.name }
                val chosen = person.roleId?.let { "role:$it" } ?: person.role
                Pick(pages.people_roleOf(name), given, chosen) { picked ->
                    val named = report.roles.find { "role:${it.id}" == picked }
                    change(SettingsCommands.setRole(person.id, named?.role ?: picked, named?.id)) {}
                }
            }
        }
        if (person.role != "owner") Button(pages.people_remove, { removing = true }, Modifier.fillMaxWidth())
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
