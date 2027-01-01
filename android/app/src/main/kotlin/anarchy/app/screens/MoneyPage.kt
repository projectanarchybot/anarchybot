// Money on a phone (web/src/things/MoneyPage.svelte): the month, what it went to, what is to pay, the
// subscriptions and the latest spendings. Values stay out of screenshots.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.IconButton
import anarchy.app.ui.Look
import anarchy.app.ui.Say
import anarchy.app.ui.shortDay
import anarchy.shared.contract.Item
import anarchy.shared.contract.MoneyOfMonth
import anarchy.shared.generated.Categories
import anarchy.shared.generated.EnPageWords
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.generated.PtPageWords
import anarchy.shared.glance.locale
import anarchy.shared.glance.money
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.shared.look.pageWords
import anarchy.shared.state.PageQuestions
import anarchy.shared.state.TeamState
import anarchy.shared.things.Money
import anarchy.shared.things.amount
import anarchy.shared.things.dateOrNull
import anarchy.shared.things.dayLabel
import anarchy.shared.things.daysUntil
import anarchy.shared.things.field
import anarchy.shared.things.homeCurrency
import anarchy.shared.things.monthSaid
import android.content.ClipData
import android.content.ClipboardManager
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.longOrNull
import java.time.LocalDate
import java.time.YearMonth
import java.time.ZoneId
import java.time.format.TextStyle
import kotlin.math.abs

/** A subscription not used for this long is told. */
private const val UNUSED_MONTHS = 3L
private const val BILLS_SHOWN = 2
private const val CATEGORIES_SHOWN = 4
private val ROUND_CENTS = Regex("[.,]00(?!\\d)")

private val MONEY_KINDS = listOf("expense", "bill", "subscription")

@Composable
fun MoneyScreen(
    activity: MainActivity,
    state: TeamState,
    way: Way,
) {
    Secret(activity)
    val w = LocalWords.current
    val pages = pageWords()
    val colors = LocalColors.current
    var back by rememberSaveable { mutableIntStateOf(0) }
    val month = YearMonth.now().minusMonths(back.toLong())
    val asked = PageQuestions.money(month.toString())
    val bills = PageQuestions.waiting("bill")
    val subscriptions = PageQuestions.waiting("subscription")
    LaunchedEffect(state.workspace?.itemsRev, month) {
        activity.graph.tell {
            read(asked)
            read(bills)
            read(subscriptions)
        }
    }
    val money =
        remember(state.read[asked.name]) { state.readAs(asked.name, MoneyOfMonth.serializer()) }
    val toPay = remember(state.read[bills.name], state.writes) { state.things(bills.name).filter { it.doneAt == null } }
    val subscribed =
        remember(state.read[subscriptions.name], state.writes) { state.things(subscriptions.name).filter { it.doneAt == null } }
    var writing by rememberSaveable(stateSaver = wired(Writing.serializer())) { mutableStateOf<Writing?>(null) }
    var everyBill by rememberSaveable { mutableStateOf(false) }
    var everySubscription by rememberSaveable { mutableStateOf(false) }
    var copied by remember { mutableStateOf<String?>(null) }
    val today = LocalDate.now()
    val months = money?.months.orEmpty()
    val main = months.firstOrNull()
    val unusedBefore = today.minusMonths(UNUSED_MONTHS)
    val unused = subscribed.filter { dateOrNull(it.field("used").ifEmpty { null })?.isBefore(unusedBefore) == true }
    val helper = state.bots.firstOrNull()

    fun add(
        kind: String = "expense",
        start: Begun = Begun(),
    ) {
        writing = Writing(if (kind == "expense") MONEY_KINDS else listOf(kind), start = start)
    }

    fun change(item: Item) {
        if (state.participates) writing = Writing(listOf(item.kind), item)
    }

    fun monthName(at: YearMonth) = at.month.getDisplayName(TextStyle.FULL, w.locale)

    fun written(
        cents: Long,
        currency: String,
    ) = w.money(Money(cents, currency))

    fun categoryName(written: String): String {
        val known = categoryOf(written)
        return known?.let { pages.things_categories[it] } ?: written.ifEmpty { pages.things_noCategory }
    }

    val actions =
        @Composable {
            if (state.participates) AddButton(pages.things_kinds_add["expense"].orEmpty(), "addMoney") { add() }
        }
    PageList(activity, state, way, "dinheiro", "money", actions, 20) {
        if (money != null) {
            item {
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.Bottom) {
                    Column(Modifier.weight(1f)) {
                        val at =
                            month
                                .atDay(1)
                                .atStartOfDay(ZoneId.systemDefault())
                                .toInstant()
                                .toEpochMilli()
                        val title = w.monthSaid(at, today)
                        Say(
                            title.replaceFirstChar(Char::titlecase),
                            size = LetterSizes.s13,
                            color = colors.muted,
                        )
                        Say(
                            written(main?.total ?: 0, main?.currency ?: homeCurrency(w.language)),
                            size = LetterSizes.s34,
                            weight = FontWeight.SemiBold,
                        )
                        if (main != null && main.before != 0L) {
                            // A round difference is said without cents.
                            val difference = written(abs(main.total - main.before), main.currency).replace(ROUND_CENTS, "")
                            val previous = monthName(month.minusMonths(1))
                            val less = main.total <= main.before
                            Say(
                                if (less) pages.things_less(difference, previous) else pages.things_more(difference, previous),
                                color = if (less) colors.greenInk else colors.orangeInk,
                                weight = FontWeight.Medium,
                            )
                        }
                        months.drop(1).forEach { Say(written(it.total, it.currency), weight = FontWeight.SemiBold) }
                    }
                    IconButton(Icons.chevronLeft, pages.things_previousMonth, { back += 1 }, size = 44.dp)
                    IconButton(Icons.chevronRight, pages.things_nextMonth, { back -= 1 }, size = 44.dp, enabled = back > 0)
                }
            }
        }
        val nothing = money != null && toPay.isEmpty() && subscribed.isEmpty() && months.isEmpty()
        if (nothing && state.participates) {
            item {
                val names = pages.things_moneyExamples_name
                Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
                    Heading(pages.things_examplesTitle)
                    Examples(state, names.zip(pages.things_moneyExamples_detail)) { name ->
                        add(pages.things_moneyExamples_kind[names.indexOf(name)], Begun(name))
                    }
                }
            }
        }
        if (toPay.isNotEmpty()) {
            item {
                Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
                    Heading(pages.things_toPay)
                    Card {
                        (if (everyBill) toPay else toPay.take(BILLS_SHOWN)).forEach { bill ->
                            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                                Column(Modifier.weight(1f).heightIn(min = 44.dp).clickable(role = Role.Button) { change(bill) }) {
                                    Say(bill.title, weight = FontWeight.SemiBold, lines = 2)
                                    due(bill)?.let { (text, late) ->
                                        Say(text, size = LetterSizes.s13, color = if (late) colors.orangeInk else colors.muted)
                                    }
                                }
                                bill.amount?.let { Say(w.money(it), weight = FontWeight.Medium) }
                                val code = bill.field("pay_code")
                                if (code.isNotEmpty()) {
                                    IconButton(Icons.copy, pages.things_copyCode(bill.title), {
                                        val board = activity.getSystemService(ClipboardManager::class.java)
                                        board.setPrimaryClip(ClipData.newPlainText(bill.title, code))
                                        copied = bill.id
                                    }, size = 44.dp, fill = colors.field)
                                }
                            }
                        }
                    }
                    if (toPay.size > BILLS_SHOWN && !everyBill) {
                        Button(pages.things_seeAll(toPay.size), { everyBill = true }, look = Look.Quiet, height = 44.dp)
                    }
                    val note =
                        when {
                            copied != null -> w.copied
                            helper != null -> pages.things_neverPays(helper.name)
                            else -> pages.things_youPay
                        }
                    Say(note, size = LetterSizes.s13, color = colors.muted)
                }
            }
        }
        if (months.isNotEmpty()) {
            item {
                Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
                    Heading(pages.things_whereTo)
                    Card {
                        months.forEach { one ->
                            val amounts = one.categories.map { it.categoryOfPair() to it.centsOfPair() }
                            val most = amounts.maxOfOrNull { it.second }?.coerceAtLeast(1) ?: 1
                            amounts.take(CATEGORIES_SHOWN).forEach { (category, cents) ->
                                val look = Categories.find { it.key == categoryOf(category) }
                                Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(6.dp)) {
                                    Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(8.dp)) {
                                        Say(categoryName(category), Modifier.weight(1f), weight = FontWeight.Medium, lines = 1)
                                        Say(written(cents, one.currency), weight = FontWeight.Medium)
                                    }
                                    Box(Modifier.fillMaxWidth().height(6.dp).background(colors.line, CircleShape)) {
                                        val tone = look?.tone ?: "field"
                                        Box(
                                            Modifier
                                                .fillMaxWidth(cents.toFloat() / most)
                                                .height(6.dp)
                                                .background(if (tone == "field") colors.muted else colors.named(tone), CircleShape),
                                        )
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        if (subscribed.isNotEmpty()) {
            item {
                Card {
                    Say(pages.things_subscriptions, size = LetterSizes.s16, weight = FontWeight.SemiBold)
                    val pays = money?.subscriptions.orEmpty().map { written(it.monthly, it.currency) }
                    val sentence = pages.things_youPayMonthly(pays)
                    Say(if (unused.isEmpty()) sentence else "$sentence ${pages.things_unused(unused.size)}")
                    (if (everySubscription) subscribed else unused).forEach { one ->
                        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                            Column(Modifier.weight(1f).heightIn(min = 44.dp).clickable(role = Role.Button) { change(one) }) {
                                Say(one.title, weight = FontWeight.SemiBold, lines = 2)
                                if (one in unused) {
                                    dateOrNull(one.field("used").ifEmpty { null })?.let {
                                        val since = it.month.getDisplayName(TextStyle.FULL, w.locale)
                                        Say(pages.things_unusedSince(since), size = LetterSizes.s13, color = colors.muted)
                                    }
                                }
                            }
                            one.amount?.let { Say(w.money(it), weight = FontWeight.Medium) }
                            if (state.participates && one in unused) {
                                val name = pages.things_cancelNamed(one.title)
                                val request = pages.things_cancelRequest(one.title, one.field("how_to_cancel"))
                                Button(
                                    w.cancel,
                                    { askHelper(state, way, "", request) },
                                    Modifier.semantics { contentDescription = name },
                                    height = 44.dp,
                                )
                            }
                        }
                    }
                    if (subscribed.size > unused.size) {
                        Button(
                            if (everySubscription) pages.things_seeFewer else pages.things_seeAll(subscribed.size),
                            { everySubscription = !everySubscription },
                            look = Look.Quiet,
                            height = 44.dp,
                        )
                    }
                }
            }
        }
        val last = money?.last.orEmpty()
        if (last.isNotEmpty()) {
            item {
                Column(Modifier.fillMaxWidth(), Arrangement.spacedBy(4.dp)) {
                    Say(pages.things_latest, size = LetterSizes.s16, weight = FontWeight.SemiBold)
                    last.forEach { spent ->
                        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                            Column(Modifier.weight(1f).heightIn(min = 52.dp).clickable(role = Role.Button) { change(spent) }) {
                                Say(spent.title, weight = FontWeight.SemiBold, lines = 2)
                                Say(added(state, spent), size = LetterSizes.s13, color = colors.muted)
                            }
                            spent.amount?.let { Say(w.money(it), weight = FontWeight.Medium) }
                        }
                    }
                }
            }
        }
    }
    writing?.let { form ->
        ThingForm(activity, state, form.kinds, form.item, { writing = null }, form.start) { askHelper(state, way, "recibo") }
    }
}

/** The category a person or a bot wrote, in any language of the screen; any other word stays as it is. */
private fun categoryOf(written: String): String? {
    val said = written.trim().lowercase()
    return Categories
        .map { it.key }
        .find { key -> listOf(PtPageWords, EnPageWords).any { it.things_categories[key]?.lowercase() == said } }
}

private fun kotlinx.serialization.json.JsonArray.categoryOfPair(): String = (getOrNull(0) as? JsonPrimitive)?.content.orEmpty()

private fun kotlinx.serialization.json.JsonArray.centsOfPair(): Long = (getOrNull(1) as? JsonPrimitive)?.longOrNull ?: 0

/** When a bill is due, and whether that is now or gone by. */
@Composable
private fun due(bill: Item): Pair<String, Boolean>? {
    val w = LocalWords.current
    val pages = pageWords()
    val day = dateOrNull(bill.day) ?: return null
    val today = LocalDate.now()
    val days = daysUntil(day, today)
    return when {
        days == 0L -> pages.things_dueToday to true
        days < 0 -> pages.things_overdue(w.shortDay(day)) to true
        else -> dayLabel(w, pages, day, today) to false
    }
}

/** When and how a spending was noted, and by whom when not by the person. */
@Composable
private fun added(
    state: TeamState,
    spent: Item,
): String {
    val w = LocalWords.current
    val pages = pageWords()
    val today = LocalDate.now()
    val day = dateOrNull(spent.day) ?: today
    val how =
        when (spent.field("from")) {
            "photo" -> pages.things_fromPhoto
            "voice" -> pages.things_fromVoice
            "notice" -> pages.things_fromNotice
            else -> null
        }
    val mine = spent.madeBy == state.me || spent.madeBy == state.myName
    return listOfNotNull(dayLabel(w, pages, day, today), how, if (mine) null else pages.things_by(spent.madeBy))
        .joinToString(", ")
}
