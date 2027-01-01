// The page of a service: what it is for, whose the account is, which bots use it and how far each goes
// (web/src/shop/ServiceDialog.svelte).
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Look
import anarchy.app.ui.Pick
import anarchy.app.ui.Say
import anarchy.app.ui.Segmented
import anarchy.app.ui.Sheet
import anarchy.app.ui.Submit
import anarchy.shared.contract.Agent
import anarchy.shared.contract.Connector
import anarchy.shared.contract.ListedService
import anarchy.shared.contract.ServerSettings
import anarchy.shared.contract.StoreCommands
import anarchy.shared.generated.Art
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.generated.PageWords
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.pageWords
import anarchy.shared.state.PageQuestions
import anarchy.shared.state.TeamState
import anarchy.shared.things.Door
import anarchy.shared.things.Standing
import anarchy.shared.things.changedLevels
import anarchy.shared.things.doorOf
import anarchy.shared.things.linkOf
import anarchy.shared.things.partsOf
import anarchy.shared.things.saidIn
import anarchy.shared.things.standingIn
import anarchy.shared.things.standingOf
import anarchy.shared.things.withList
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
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
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay

/** What each bot may do with a linked service, from nothing to all of it. */
private val LEVELS = listOf("none", "reads", "asks", "does")

private const val REVOKE_AT_GOOGLE = "https://myaccount.google.com/permissions"

/** Asks again what is linked whenever the server says it changed. */
@Composable
fun FollowConnectors(
    activity: MainActivity,
    state: TeamState,
) = LaunchedEffect(state.workspace?.connectorsRev) { activity.graph.tell { read(PageQuestions.settings) } }

fun TeamState.settings(): ServerSettings? = readAs("settings", ServerSettings.serializer())

/** How a service stands, said under its name, with the colour of that. */
private fun statusOf(
    pages: PageWords,
    service: ListedService,
    services: List<ListedService>,
    settings: ServerSettings?,
    connector: Connector?,
): Pair<String, String> {
    val listing = connector?.listing ?: "down".takeIf { service.key in settings?.store?.down.orEmpty() }
    if (listing != null) return pages.shop_listing[listing].orEmpty() to if (listing == "unchecked") "muted" else "red"
    val standing = standingIn(service, services, settings)
    if (connector == null) {
        val used = accountsOf(service, settings)
        val signed = used.find { it.signedIn }
        return when {
            signed != null -> pages.shop_signedAs(signed.name) to "green"
            used.isNotEmpty() -> pages.shop_withPassword(used.first().name) to "muted"
            standing == Standing.Off -> pages.shop_official(service.name) to "muted"
            else -> pages.shop_isLinked to "green"
        }
    }
    return when (standing) {
        Standing.Ended -> pages.shop_enterAgain to "red"
        Standing.Unfinished -> pages.shop_unfinished to "muted"
        Standing.Wrong -> pages.connectors_errors[connector.error.orEmpty()].orEmpty() to "red"
        else -> (if (connector.mine) pages.shop_linkedMine else pages.shop_linkedHouse) to "green"
    }
}

/** The accounts of E-mail or of Agenda that already are of Google, for the part that goes into them. */
private fun accountsOf(
    service: ListedService,
    settings: ServerSettings?,
) = if (service.enters != "app") {
    emptyList()
} else {
    val google = settings?.google
    (if (service.key == "google-gmail") google?.mail else google?.calendar).orEmpty()
}

@Composable
fun ServiceSheet(
    activity: MainActivity,
    state: TeamState,
    way: Way,
    opened: Opened,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    val linking = activity.graph.linking
    val tongue = tongue()
    val data = shopData(tongue) ?: return
    FollowConnectors(activity, state)
    val settings = state.settings()
    val services = remember(data, settings?.store) { data.table.services.withList(settings?.store) }
    val service = services.find { it.key == opened.key } ?: return
    val words = service.saidIn(tongue, data.said)
    val connector = linkOf(service, settings?.connectors.orEmpty())
    val standing = standingIn(service, services, settings)
    val mayChange = state.participates && (connector == null || connector.mine || state.manages)
    var house by rememberSaveable(opened.key) { mutableStateOf(false) }
    var chosen by rememberSaveable(opened.key) { mutableStateOf(emptyMap<String, String>()) }
    var about by rememberSaveable(opened.key) { mutableStateOf(false) }
    var saving by remember(opened.key) { mutableStateOf(false) }
    var refused by remember(opened.key) { mutableStateOf("") }

    LaunchedEffect(standing, linking.step) {
        // Back from the page of the service: nothing is left to wait for.
        if (standing == Standing.Linked && (linking.step == LinkStep.Waiting || linking.step == LinkStep.Closed)) linking.reset()
        if (linking.step == LinkStep.Waiting) {
            delay(SIGN_IN_MS)
            linking.slow()
        }
    }

    fun site(address: String) = open(activity, address)

    /** A change the server takes now or refuses, and the sheet closes once taken. */
    fun change(command: anarchy.shared.contract.Command) {
        if (saving) return
        saving = true
        refused = ""
        activity.change(command, {
            saving = false
            refused = it
        }) {
            activity.graph.tell { read(PageQuestions.settings) }
            linking.close()
        }
    }

    Sheet(service.name, linking::close) {
        val (said, tone) = statusOf(pages, service, services, settings, connector)
        Row(horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = Alignment.CenterVertically) {
            ServiceMark(activity, service, 60.dp)
            Column(Modifier.weight(1f)) {
                Say(words.firstOrNull().orEmpty(), weight = FontWeight.Medium)
                val ink =
                    when (tone) {
                        "green" -> colors.greenInk
                        "red" -> colors.redInk
                        else -> colors.muted
                    }
                Say(said, Modifier.testTag("serviceStatus").semantics { liveRegion = LiveRegionMode.Polite }, LetterSizes.s13, ink)
            }
        }
        Failure(refused)
        Failure(linking.failure)
        if (linking.step == LinkStep.Slow) Failure(pages.shop_slow)

        val waiting = linking.step == LinkStep.Waiting || linking.step == LinkStep.Closed
        val door = doorOf(service, settings)
        val byHere = door == Door.Here && service.enters in listOf("browser", "open", "app")
        // What is linked already still says who uses it.
        val soon = door == Door.Soon && (connector == null || standing != Standing.Linked)

        if (waiting) {
            Say(pages.shop_finish(service.name), weight = FontWeight.SemiBold)
            if (linking.step == LinkStep.Closed) {
                Say(pages.shop_closed, size = LetterSizes.s13, color = colors.muted)
                Button(pages.shop_tryAgain, { linking.start(activity, service.key, house) }, Modifier.testTag("serviceRetry"))
            }
        } else {
            if (standing == Standing.Ended) {
                val bots =
                    connector
                        ?.bots
                        .orEmpty()
                        .map { state.agent(it.agentId).name }
                        .filter { it.isNotEmpty() }
                val without = if (bots.isEmpty()) "" else " " + pages.shop_without(bots.joinToString(", "))
                Say(pages.shop_ended(service.name) + without)
            }
            if (linking.step == LinkStep.Unwelcome) Say(pages.shop_unwelcome)
            if (linking.step == LinkStep.AtTheComputer) AtTheComputer(activity, service.name)
            if (connector != null && standing == Standing.Linked) {
                WhoUses(pages, state.bots, connector, chosen, mayChange) { bot, level -> chosen = chosen + (bot to level) }
                if (service.money) Note(Icons.wallet, pages.shop_moneyAsks)
            } else if (standing != Standing.Ended) {
                Say(words.getOrNull(1).orEmpty())
            }
            if (service.middle) Note(Icons.shield, pages.shop_middleWarning(service.name))
            if (soon) Say(pages.shop_soon, color = colors.muted)
            if (service.enters == "parts" && !soon) {
                Say(pages.shop_parts, weight = FontWeight.SemiBold)
                services.partsOf(service).forEach { part ->
                    ServiceRow(activity, pages, tongue, data, part, standingIn(part, services, settings)) {
                        linking.open(opened.copy(key = part.key))
                    }
                }
            }
            if (door == Door.Web) {
                Note(Icons.globe, w.app_fillInBrowser)
                activity.graph.session?.server?.let { server ->
                    Button(pages.shop_openSite("anarchy"), { site("${server.origin}/#/prontos") })
                }
            }
            if (accountsOf(service, settings).any { it.signedIn }) {
                val where = if (service.key == "google-gmail") pages.shop_removedInMail else pages.shop_removedInAgenda
                Say(where, size = LetterSizes.s13, color = colors.muted)
            }
            if (service.registration == "google" && standing != Standing.Off) {
                Say(pages.shop_revoke, size = LetterSizes.s13, color = colors.muted)
                Button(pages.shop_revokeLink, { site(REVOKE_AT_GOOGLE) }, look = Look.Quiet)
            }
            if (state.participates && !soon && words.size > 2) {
                Say(pages.shop_tryAsking, weight = FontWeight.SemiBold)
                words.drop(2).forEach { request ->
                    Row(
                        Modifier
                            .fillMaxWidth()
                            .heightIn(min = 48.dp)
                            .clip(RoundedCornerShape(16.dp))
                            .background(colors.field)
                            .clickable(role = Role.Button) {
                                val bot = connector?.bots?.firstOrNull()?.agentId
                                linking.close()
                                if (bot == null) {
                                    askHelper(state, way, "", request)
                                } else {
                                    way.go(Place.Chat(null, listOf(bot), asking = request))
                                }
                            }.padding(horizontal = 14.dp, vertical = 8.dp),
                        Arrangement.spacedBy(10.dp),
                        Alignment.CenterVertically,
                    ) {
                        Say(request, Modifier.weight(1f))
                        Icon(Icons.arrowUp, colors.muted, size = 16.dp)
                    }
                }
            }
            if (connector == null && state.participates && byHere && service.enters != "app") {
                if (state.manages) {
                    Say(pages.shop_whose, weight = FontWeight.SemiBold)
                    Segmented(pages.shop_whose, listOf(false to pages.shop_onlyMine, true to pages.shop_house), house, { house = it })
                }
                Note(Icons.shield, if (service.enters == "browser") pages.shop_signsIn(service.name) else pages.shop_opens)
            }
            if (about) {
                Button(pages.shop_website, { site(service.site) })
                service.privacy?.let { address -> Button(pages.shop_privacy, { site(address) }) }
            }
        }

        // What the button at the foot does, when it does anything.
        val start: () -> Unit = {
            // Signing in again keeps whose the account is.
            linking.start(activity, service.key, connector?.let { !it.mine } ?: house)
        }
        val moved = connector?.listing == "moved" && changedLevels(connector.bots, chosen).isEmpty()
        val busy = saving || linking.step == LinkStep.Busy
        val primary: Pair<String, () -> Unit>? =
            when {
                waiting || !byHere -> null
                service.enters == "app" ->
                    (pages.shop_link to start).takeIf { state.participates && accountsOf(service, settings).none { it.signedIn } }
                !mayChange -> null
                standing == Standing.Linked && !moved ->
                    w.form_save to {
                        val levels = changedLevels(connector!!.bots, chosen)
                        if (levels.isEmpty()) linking.close() else change(StoreCommands.setServiceLevels(connector.id, levels))
                    }
                standing == Standing.Linked -> pages.shop_enterAgainNow to start
                connector == null && service.key in settings?.store?.down.orEmpty() -> null
                linking.step == LinkStep.Slow || standing == Standing.Wrong -> pages.shop_tryAgain to start
                standingOf(connector) == Standing.Ended -> pages.shop_enterAgainNow to start
                standingOf(connector) == Standing.Unfinished -> pages.shop_enter to start
                else -> pages.shop_link to start
            }
        if (primary != null) Submit(primary.first, primary.second, Modifier.testTag("serviceGo"), enabled = !busy)
        if (connector != null && mayChange) {
            Button(
                pages.shop_unlink,
                { change(StoreCommands.unlinkService(connector.id)) },
                Modifier.fillMaxWidth().testTag("serviceUnlink"),
                Look.Quiet,
                enabled = !busy,
            )
        } else if (connector == null && !waiting) {
            Button(pages.shop_site, { about = !about }, Modifier.fillMaxWidth(), Look.Quiet)
        }
        Button(w.cancel, linking::close, Modifier.fillMaxWidth(), Look.Quiet)
    }
}

/** [name] is linked only at the computer of the server: said so, with a notice to take along. */
@Composable
private fun AtTheComputer(
    activity: MainActivity,
    name: String,
) {
    val pages = pageWords()
    var told by rememberSaveable(name) { mutableStateOf(false) }
    var refused by remember(name) { mutableStateOf("") }
    Say(pages.connectors_atTheComputer, Modifier.semantics { liveRegion = LiveRegionMode.Polite })
    Failure(refused)
    if (told) {
        Say(pages.connectors_told, size = LetterSizes.s13, color = LocalColors.current.muted)
    } else {
        Button(pages.connectors_tellComputer, { activity.change(StoreCommands.askAtTheComputer(name), { refused = it }) { told = true } })
    }
}

@Composable
private fun WhoUses(
    pages: PageWords,
    bots: List<Agent>,
    connector: Connector,
    chosen: Map<String, String>,
    mayChange: Boolean,
    choose: (String, String) -> Unit,
) {
    val colors = LocalColors.current
    Say(pages.shop_who, weight = FontWeight.SemiBold)
    if (bots.isEmpty()) Say(pages.shop_noBots, size = LetterSizes.s13, color = colors.muted)
    bots.forEach { bot ->
        val level = chosen[bot.id] ?: connector.bots.find { it.agentId == bot.id }?.level ?: "none"
        Faced(bot, 36.dp, after = {
            if (mayChange) {
                Pick(pages.shop_levelOf(bot.name), LEVELS.map { it to pages.shop_levels[it].orEmpty() }, level, Modifier.width(168.dp)) {
                    choose(bot.id, it)
                }
            } else {
                Say(pages.shop_levels[level].orEmpty(), size = LetterSizes.s13, color = colors.muted)
            }
        }) { Say(bot.name, weight = FontWeight.Medium, lines = 2) }
    }
}

/** A short line with its drawing, said under what it is about. */
@Composable
fun Note(
    art: Art,
    text: String,
) {
    val colors = LocalColors.current
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Icon(art, colors.muted, size = 17.dp)
        Say(text, Modifier.weight(1f), LetterSizes.s13, colors.muted)
    }
}
