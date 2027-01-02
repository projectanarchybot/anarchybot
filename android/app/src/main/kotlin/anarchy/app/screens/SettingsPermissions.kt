// What the person asks of all the bots, what already goes without asking and how long a request waits
// (web/src/settings/RulesCard.svelte, StandingCard.svelte and WaitCard.svelte).
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.Entry
import anarchy.app.ui.Field
import anarchy.app.ui.IconButton
import anarchy.app.ui.Look
import anarchy.app.ui.Pick
import anarchy.app.ui.Say
import anarchy.app.ui.Switch
import anarchy.app.ui.shortDay
import anarchy.shared.contract.Leave
import anarchy.shared.contract.MineCommands
import anarchy.shared.contract.RequestWaits
import anarchy.shared.contract.Rule
import anarchy.shared.contract.Standing
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.generated.PageWords
import anarchy.shared.generated.Words
import anarchy.shared.glance.money
import anarchy.shared.look.BotFace
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.shared.look.pageWords
import anarchy.shared.state.TeamState
import anarchy.shared.things.Money
import anarchy.shared.things.SettingsCard
import anarchy.shared.things.settingsReader
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import kotlinx.serialization.builtins.ListSerializer

private const val RULE_MOST = 300
private const val HOUR_MS = 3_600_000L
private const val DAY_MS = 24 * HOUR_MS
private val OFFERED = listOf(HOUR_MS, 6 * HOUR_MS, DAY_MS, 3 * DAY_MS, 7 * DAY_MS)

@Composable
internal fun PermissionsSection(
    activity: MainActivity,
    state: TeamState,
) {
    HeardCard(activity, state)
    RulesCard(activity, state)
    if (SettingsCard.CONFIANCA.has(state.settingsReader())) {
        StandingCard(activity, state)
        WaitCard(activity)
    }
    DeedsCard(activity, state, null)
}

@Composable
private fun RulesCard(
    activity: MainActivity,
    state: TeamState,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val serializer = ListSerializer(Rule.serializer())
    val told = told(activity, MineCommands.rules(), "rules", serializer)
    var written by rememberSaveable { mutableStateOf("") }
    var failure by rememberSaveable { mutableStateOf("") }

    fun again() = told.answer.ask(activity, w, MineCommands.rules(), "rules", serializer)

    TitledCard(Icons.hand, "orange", pages.rules_title) {
        Say(pages.rules_help, size = LetterSizes.s13, color = LocalColors.current.muted)
        Failure(failure.ifEmpty { told.answer.failure })
        told.value.orEmpty().forEach { rule ->
            Row(Modifier.fillMaxWidth().heightIn(min = BUTTON), Arrangement.spacedBy(8.dp), Alignment.CenterVertically) {
                Say(rule.text, Modifier.weight(1f))
                if (state.participates) {
                    IconButton(Icons.x, pages.rules_remove(rule.text), {
                        failure = ""
                        activity.change(MineCommands.removeRule(rule.id), { failure = it }) { again() }
                    })
                }
            }
        }
        if (state.participates) {
            Field(
                written,
                { written = it.take(RULE_MOST) },
                pages.rules_placeholder,
                Modifier.testTag("ruleText"),
                boxed = true,
                label = pages.rules_title,
            )
            Button(pages.rules_add, {
                val text = written.trim()
                failure = ""
                activity.change(MineCommands.addRule(text), { failure = it }) {
                    written = ""
                    again()
                }
            }, Modifier.fillMaxWidth().testTag("addRule"), enabled = written.isNotBlank())
        }
    }
}

private fun PageWords.areaNamed(area: String) =
    when (area) {
        "calendar" -> trust_areas_calendar
        "mail" -> trust_areas_mail
        "messages" -> trust_areas_messages
        "purchases" -> trust_areas_purchases
        "files" -> trust_areas_files
        else -> area
    }

private fun PageWords.leaveSaid(
    leave: Leave,
    words: Words,
): String {
    fun amount(cents: Long) = words.money(Money(cents, leave.currency))
    return when (leave.kind) {
        "yes" -> leave.what
        "alone" -> standing_alone
        "area" -> standing_area(areaNamed(leave.area))
        "app" -> standing_app(leave.name)
        "spends" -> standing_spends(leave.name, leave.tool)
        "site" -> standing_site(leave.site)
        "pays" -> standing_pays(payAlone_upTo(amount(leave.eachLimit), amount(leave.dayLimit)))
        // One from a newer server, which this app has no words for: it can still be taken back.
        else -> leave.name.ifEmpty { leave.what }
    }
}

@Composable
private fun StandingCard(
    activity: MainActivity,
    state: TeamState,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    val told = told(activity, MineCommands.standing(), "standing", Standing.serializer())
    var failure by rememberSaveable { mutableStateOf("") }

    fun takeBack(key: String?) {
        failure = ""
        activity.change(MineCommands.takeBack(key), { failure = it }) {
            told.answer.ask(activity, w, MineCommands.standing(), "standing", Standing.serializer())
        }
    }

    TitledCard(Icons.shield, "green", pages.standing_title) {
        Failure(failure.ifEmpty { told.answer.failure })
        val leaves = told.value?.leaves ?: return@TitledCard
        if (leaves.isEmpty()) Say(pages.standing_none, size = LetterSizes.s13, color = colors.muted)
        leaves.forEach { leave ->
            val agent = state.agent(leave.agentId)
            val what = pages.leaveSaid(leave, w)
            val since = leave.since?.let { pages.standing_since(w.shortDay(dayOf(it))) }
            val uses = leave.uses?.let(pages::standing_uses)
            val under =
                if (leave.uses == 0) pages.standing_uses(0) else listOfNotNull(since, uses).joinToString(", ")
            Entry(what, under, lead = { BotFace(agent.shape, colors.named(agent.color), size = 36.dp) }, end = {
                Button(
                    pages.standing_takeBack,
                    { takeBack(leave.key) },
                    Modifier.described(pages.standing_takeBackOf(what)),
                    height = BUTTON,
                )
            })
        }
        if (leaves.size > 1) {
            Button(pages.standing_takeBackAll, { takeBack(null) }, Modifier.fillMaxWidth(), Look.Quiet)
        }
    }
}

@Composable
private fun WaitCard(activity: MainActivity) {
    val w = LocalWords.current
    val pages = pageWords()
    val told = told(activity, MineCommands.requestWaits(), "requestWaits", RequestWaits.serializer())
    val waits = told.value ?: return
    var failure by rememberSaveable { mutableStateOf("") }

    fun choose(
        lasts: Long,
        mail: Boolean,
    ) {
        failure = ""
        activity.change(MineCommands.setRequestWaits(lasts, mail), { failure = it }) {
            told.answer.ask(activity, w, MineCommands.requestWaits(), "requestWaits", RequestWaits.serializer())
        }
    }

    fun said(lasts: Long) =
        if (lasts >= DAY_MS && lasts % DAY_MS == 0L) {
            pages.standing_days((lasts / DAY_MS).toInt())
        } else {
            pages.standing_hours(maxOf(1, Math.round(lasts.toDouble() / HOUR_MS).toInt()))
        }

    Card {
        Failure(failure)
        // The server's own time is offered too, where it is none of these.
        val times = (OFFERED + waits.lasts).distinct().sorted()
        Say(pages.standing_wait)
        Pick(pages.standing_wait, times.map { it.toString() to said(it) }, waits.lasts.toString()) {
            choose(it.toLong(), waits.mail)
        }
        val help =
            when {
                !waits.mailAccount -> pages.standing_noMail
                waits.lasts < 2 * HOUR_MS -> pages.standing_afterHalf
                else -> pages.standing_afterHour
            }
        Switch(pages.standing_mail, waits.mail, help, enabled = waits.mailAccount || waits.mail) {
            choose(waits.lasts, it)
        }
    }
}
