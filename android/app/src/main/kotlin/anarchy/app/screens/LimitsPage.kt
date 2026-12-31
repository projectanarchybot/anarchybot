// The limits of the accounts, as the screen of the web on a phone (web/src/limits). They are asked
// when the screen opens and on the button, never by a loop.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.IconButton
import anarchy.app.ui.Meter
import anarchy.app.ui.Say
import anarchy.app.ui.Tag
import anarchy.app.ui.Title
import anarchy.app.ui.comingAt
import anarchy.app.ui.shortDay
import anarchy.app.ui.timeOf
import anarchy.app.ui.weekday
import anarchy.shared.contract.AccountLimit
import anarchy.shared.contract.LimitWindow
import anarchy.shared.contract.SettingsCommands
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.generated.PageWords
import anarchy.shared.glance.locale
import anarchy.shared.look.BrandMark
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.brand
import anarchy.shared.look.pageWords
import anarchy.shared.state.PageQuestions
import anarchy.shared.state.TeamState
import anarchy.shared.things.leftOf
import anarchy.shared.things.timeLeft
import anarchy.shared.things.toneOf
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.serialization.builtins.ListSerializer
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.TextStyle
import java.time.temporal.ChronoUnit

/** The names of the programs that run the models, as web/src/lib/texts.ts writes them. */
internal val ENGINE_NAMES = mapOf("claude" to "Claude", "codex" to "Codex")

@Composable
fun LimitsScreen(
    activity: MainActivity,
    state: TeamState,
    way: Way,
) {
    val pages = pageWords()

    fun ask() = activity.graph.tell { read(PageQuestions.accountLimits) }
    LaunchedEffect(Unit) { ask() }
    val accounts = state.readAs("accountLimits", ListSerializer(AccountLimit.serializer()))
    val again = @Composable { IconButton(Icons.refresh, pages.limits_refresh, ::ask, size = 44.dp) }

    Section(pages.limits_title, way, state, again) {
        Listing(activity, state, "limits", 14) {
            if (accounts == null) {
                item { Say(pages.limits_loading, color = LocalColors.current.muted) }
                return@Listing
            }
            items(accounts, key = { it.id }) { account ->
                AccountCard(pages, account) {
                    activity.graph.tell { askOnce(SettingsCommands.useAccount(account.id)) { ask() } }
                }
            }
            item { Say(pages.limits_legend, size = LetterSizes.s13, color = LocalColors.current.muted) }
        }
    }
}

@Composable
internal fun AccountCard(
    pages: PageWords,
    account: AccountLimit,
    use: () -> Unit,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    val engine = account.engine
    val ownName = if (account.included) pages.accounts_included else account.name.ifEmpty { pages.accounts_mainName }
    val title = if (engine == null) account.name else "${ENGINE_NAMES[engine] ?: engine}, $ownName"
    // Charged by use: a key, of its own or of a service.
    val paid = engine == null || account.keyEnd != null || account.spentUsd != null
    val under =
        when {
            account.included -> pages.accounts_includedNote
            account.keyEnd != null -> pages.services_keyEnding(account.keyEnd.orEmpty())
            paid -> pages.accounts_noKey
            account.state == "signedOut" -> pages.accounts_noLogin
            else -> account.plan?.let(pages::limits_plan) ?: pages.limits_noPlan
        }
    Card {
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
            BrandMark(account.brand(), 40.dp) { Tile(Icons.key, "violet", 40.dp) }
            Column(Modifier.weight(1f)) {
                Say(title, weight = FontWeight.SemiBold, lines = 2)
                Say(under, size = LetterSizes.s13, color = colors.muted)
            }
        }
        when {
            account.state == "limited" ->
                Tag(account.until?.let { w.pill_backAt(comingAt(it)) } ?: pages.limits_atLimit, "red")

            account.inUse -> Tag(pages.accounts_inUse, "green")

            account.state == "signedOut" -> Tag(pages.accounts_noLogin)

            engine != null ->
                Button(
                    pages.limits_useThis,
                    use,
                    Modifier.fillMaxWidth().semantics { contentDescription = "${pages.limits_useThis}: $title" },
                )
        }
        if (account.stale) {
            val seen = account.windows.maxOfOrNull { it.seenAt } ?: 0
            Say(
                if (seen == 0L) pages.limits_noAnswer else pages.limits_noAnswerSince(comingAt(seen)),
                size = LetterSizes.s13,
                color = colors.muted,
            )
        }
        if (paid) Paid(pages, account)
        account.windows.forEach { WindowRow(pages, it) }
        if (account.windows.isEmpty() && !paid) {
            val why = if (account.state == "signedOut") pages.limits_signInToSee else pages.limits_nothingKnown
            Say(why, size = LetterSizes.s13, color = colors.muted)
        }
    }
}

/** What an account charged by use spent this month. */
@Composable
private fun Paid(
    pages: PageWords,
    account: AccountLimit,
) {
    val w = LocalWords.current
    val colors = LocalColors.current
    val spent = account.spentUsd
    if (spent == null) {
        Say(pages.limits_spentUnknown, weight = FontWeight.Medium)
    } else {
        val month = LocalDate.now().month.getDisplayName(TextStyle.FULL, w.locale)
        Title(money(pages, w.language, spent, account.estimated), size = LetterSizes.s28)
        Say(pages.limits_inMonth(month), color = colors.muted)
    }
    Say(pages.limits_byUse, size = LetterSizes.s13, color = colors.muted)
}

@Composable
private fun WindowRow(
    pages: PageWords,
    window: LimitWindow,
) {
    val w = LocalWords.current
    val colors = LocalColors.current

    // A day to come, as told in passing: "today", "tomorrow", a day of this week, or a date.
    fun dayAhead(at: Long): String {
        val day = Instant.ofEpochMilli(at).atZone(ZoneId.systemDefault()).toLocalDate()
        return when (val ahead = ChronoUnit.DAYS.between(LocalDate.now(), day)) {
            in Long.MIN_VALUE..0L -> w.today
            1L -> w.tomorrow
            else -> if (ahead < 7) w.weekday(day).replaceFirstChar { it.lowercase() } else w.shortDay(day)
        }
    }

    val length = window.minutes?.let(pages::limits_length)
    val name = window.name
    val title =
        when {
            name == null -> length ?: pages.limits_window
            length == null -> name
            else -> "$name, $length"
        }
    val left = leftOf(window)
    val (bar, ink) =
        when (toneOf(window)) {
            "red" -> colors.red to colors.redInk
            "orange" -> colors.orange to colors.orangeInk
            else -> colors.green to colors.ink
        }
    val resetsAt = window.resetsAt
    val renews =
        when {
            resetsAt != null -> pages.limits_renews("${dayAhead(resetsAt)}, ${timeOf(resetsAt)}")
            // A window that has not started counting says so by having nothing used.
            window.usedPercent == 0.0 -> pages.limits_renewsOnUse
            else -> pages.limits_renewsUnknown
        }
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
            Say(title, Modifier.weight(1f), weight = FontWeight.Medium)
            Say(left?.let { pages.limits_left(it.toString()) } ?: pages.limits_unknown, color = ink, weight = FontWeight.SemiBold)
        }
        Box {
            Meter((left ?: 0) / 100f, 40, bar, 16.dp)
            val mark = timeLeft(window, System.currentTimeMillis())
            if (mark != null) {
                Canvas(Modifier.fillMaxWidth().height(16.dp)) {
                    val width = 3.dp.toPx()
                    val x = (size.width * mark).coerceAtMost(size.width - width)
                    drawRoundRect(colors.ink, Offset(x, 0f), Size(width, size.height), CornerRadius(width / 2))
                }
            }
        }
        Say(renews, size = LetterSizes.s13, color = colors.muted)
        val warning = if (left == 0) pages.limits_reached else window.runsOutAt?.let { pages.limits_runsOut(dayAhead(it)) }
        warning?.let { Say(it, size = LetterSizes.s13, color = ink, weight = FontWeight.Medium) }
    }
}
