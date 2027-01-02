// What the bots write into pages for the person: contact, address, card and hidden words
// (web/src/sites/DataCard.svelte and its dialogs), with the pieces the other kept things share.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.ui.Button
import anarchy.app.ui.Check
import anarchy.app.ui.Choice
import anarchy.app.ui.Confirm
import anarchy.app.ui.Entry
import anarchy.app.ui.Field
import anarchy.app.ui.IconButton
import anarchy.app.ui.Look
import anarchy.app.ui.Menu
import anarchy.app.ui.Pick
import anarchy.app.ui.Say
import anarchy.app.ui.Sheet
import anarchy.app.ui.Submit
import anarchy.shared.contract.CardKept
import anarchy.shared.contract.Command
import anarchy.shared.contract.Kept
import anarchy.shared.contract.KeptCommands
import anarchy.shared.contract.PersonalData
import anarchy.shared.generated.Art
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.BotFace
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.shared.look.pageWords
import anarchy.shared.state.TeamState
import anarchy.shared.things.centsOf
import anarchy.shared.things.homeCurrency
import anarchy.shared.things.typedAmount
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp

private val CURRENCIES = listOf("BRL" to "R$", "USD" to "US$", "EUR" to "€", "GBP" to "£")
private const val NAME_MOST = 80
private const val DETAIL_MOST = 200
private const val WORD_MOST = 40

/** What is asked of what is kept: one at a time, and what came back takes the place of what was there. */
internal class Keeping(
    private val activity: MainActivity,
    private val words: anarchy.shared.generated.Words,
    private val held: Awaited<Kept>,
) {
    private val asked = Answer<Kept>()
    private var sending by mutableStateOf(false)
    val failure get() = asked.failure
    val busy get() = sending && asked.failure.isEmpty()

    fun change(
        command: Command,
        then: (Kept) -> Unit = {},
    ) {
        asked.failure = ""
        sending = true
        asked.ask(activity, words, command, "kept", Kept.serializer()) {
            sending = false
            held.answer.value = it
            then(it)
        }
    }
}

@Composable
internal fun keeping(
    activity: MainActivity,
    held: Awaited<Kept>,
): Keeping {
    val w = LocalWords.current
    return remember(held) { Keeping(activity, w, held) }
}

/** A field of these forms, its name over it. What is `hidden` is never written down with the screen. */
@Composable
internal fun Labelled(
    label: String,
    value: String,
    onChange: (String) -> Unit,
    hint: String = "",
    keyboard: KeyboardType = KeyboardType.Text,
    hidden: Boolean = false,
) {
    Say(label, weight = FontWeight.Medium)
    Field(value, onChange, hint, keyboard = keyboard, hidden = hidden, boxed = true, label = label)
}

/** One thing kept: its drawing, what it is and what of it may be shown. */
@Composable
internal fun KeptRow(
    art: Art,
    tone: String,
    title: String,
    detail: String,
    open: (() -> Unit)? = null,
    end: @Composable () -> Unit = {},
) = Entry(title, detail, open, lead = { Tile(art, tone) }, end = end)

/** Changing or forgetting one of what is kept, from the dots at the end of its row. */
@Composable
internal fun KeptMenu(
    name: String,
    edit: () -> Unit,
    forget: () -> Unit,
) {
    val pages = pageWords()
    var open by remember { mutableStateOf(false) }
    IconButton(Icons.ellipsis, pages.sites_more(name), { open = true })
    if (open) {
        val choices = listOf(Choice(pages.sites_edit, Icons.pencil) { edit() }, Choice(pages.sites_forget, Icons.trash, true) { forget() })
        Menu(name, choices, { open = false })
    }
}

/** Which bots may use something kept. */
@Composable
internal fun WhoMayUse(
    title: String,
    state: TeamState,
    chosen: List<String>,
    change: (List<String>) -> Unit,
) {
    val colors = LocalColors.current
    Say(title, weight = FontWeight.Medium)
    state.bots.forEach { bot ->
        Check(bot.name, bot.id in chosen, lead = { BotFace(bot.shape, colors.named(bot.color), size = 28.dp) }) { on ->
            change(if (on) chosen + bot.id else chosen - bot.id)
        }
    }
}

@Composable
internal fun DataCard(activity: MainActivity) {
    val pages = pageWords()
    val colors = LocalColors.current
    val held = told(activity, KeptCommands.forPages(), "kept", Kept.serializer())
    var editing by remember { mutableStateOf("") }

    TitledCard(Icons.key, "green", pages.settingsPage_groups["dados"].orEmpty()) {
        // Nothing opens before what there is has come: saving would write over it.
        val kept = held.value ?: return@TitledCard
        val card = kept.card
        val rows =
            listOf(
                Triple("contact", Icons.user, pages.sites_contact to pages.sites_forForms),
                Triple("address", Icons.mapPin, pages.sites_address to kept.details.street.ifEmpty { pages.sites_forForms }),
                Triple("card", Icons.wallet, (card?.let { pages.sites_cardEnding(it.tail) } ?: pages.sites_card) to pages.sites_onlyYes),
                Triple("hidden", Icons.eye, pages.sites_hiddenWords to pages.sites_hiddenCount(kept.hidden.size)),
            )
        rows.forEach { (part, art, said) ->
            KeptRow(art, "green", said.first, said.second, { editing = part }) {
                IconButton(Icons.chevronRight, said.first, { editing = part }, ink = colors.muted)
            }
        }
        Say(pages.sites_firstTime, size = LetterSizes.s13, color = colors.muted)
        val keeping = keeping(activity, held)
        val close = { editing = "" }
        when (editing) {
            "contact", "address" -> DetailsSheet(activity, keeping, editing, kept.details, close)
            "card" -> CardSheet(activity, keeping, card, close)
            "hidden" -> HiddenSheet(activity, keeping, kept.hidden, close)
        }
    }
}

@Composable
private fun DetailsSheet(
    activity: MainActivity,
    keeping: Keeping,
    part: String,
    details: PersonalData,
    onClose: () -> Unit,
) {
    val pages = pageWords()
    var written by remember { mutableStateOf(details) }
    Secret(activity)
    val contact = part == "contact"
    Sheet(if (contact) pages.sites_contact else pages.sites_address, onClose) {
        Failure(keeping.failure)
        if (contact) {
            Labelled(pages.sites_name, written.name, { written = written.copy(name = it.take(DETAIL_MOST)) })
            val phone = { it: String -> written = written.copy(phone = it.take(DETAIL_MOST)) }
            val email = { it: String -> written = written.copy(email = it.take(DETAIL_MOST)) }
            Labelled(pages.sites_phone, written.phone, phone, keyboard = KeyboardType.Phone)
            Labelled(pages.sites_email, written.email, email, keyboard = KeyboardType.Email)
        } else {
            Labelled(pages.sites_street, written.street, { written = written.copy(street = it.take(DETAIL_MOST)) })
            Labelled(pages.sites_city, written.city, { written = written.copy(city = it.take(DETAIL_MOST)) })
            Labelled(pages.sites_region, written.region, { written = written.copy(region = it.take(DETAIL_MOST)) })
            Labelled(pages.sites_postcode, written.postcode, { written = written.copy(postcode = it.take(DETAIL_MOST)) })
        }
        Submit(pages.sites_keepIt, { keeping.change(KeptCommands.putPersonalData(written)) { onClose() } }, enabled = !keeping.busy)
    }
}

/** A card kept is never shown again, and its ceilings change without its number being typed once more. */
@Composable
private fun CardSheet(
    activity: MainActivity,
    keeping: Keeping,
    card: CardKept?,
    onClose: () -> Unit,
) {
    val w = LocalWords.current
    val pages = pageWords()
    val typed = { ceiling: Long? -> ceiling?.let { typedAmount(it, w.language) }.orEmpty() }
    var number by remember { mutableStateOf("") }
    var holder by remember { mutableStateOf(card?.holder.orEmpty()) }
    var expiry by remember { mutableStateOf(card?.expiry.orEmpty()) }
    var currency by remember { mutableStateOf(card?.currency?.ifEmpty { null } ?: homeCurrency(w.language)) }
    var each by remember { mutableStateOf(typed(card?.eachLimit)) }
    var day by remember { mutableStateOf(typed(card?.dayLimit)) }
    var forgetting by remember { mutableStateOf(false) }
    val needsNumber = card == null || holder != card.holder || expiry != card.expiry
    val digits = number.filterNot { it.isWhitespace() || it == '-' }

    fun save() {
        // What is no amount goes as zero, which the server refuses: it never takes a ceiling away.
        val ceiling = { text: String -> if (text.isBlank()) null else centsOf(text) ?: 0L }
        val ceilings = KeptCommands.setCardCeilings(currency, ceiling(each), ceiling(day))
        val close: (Kept) -> Unit = { onClose() }
        if (digits.isEmpty() && !needsNumber) {
            keeping.change(ceilings, close)
        } else {
            keeping.change(KeptCommands.putCard(digits, holder, expiry.trim())) { keeping.change(ceilings, close) }
        }
    }

    Secret(activity)
    Sheet(pages.sites_card, onClose) {
        Failure(keeping.failure)
        val kept = if (needsNumber) "" else pages.keepEmpty
        Labelled(pages.sites_cardNumber, number, { number = it }, kept, KeyboardType.Number, hidden = true)
        Labelled(pages.sites_holder, holder, { holder = it.take(NAME_MOST) })
        Labelled(pages.sites_expiry, expiry, { expiry = it.take(5) }, "08/29")
        Say(pages.sites_currency, weight = FontWeight.Medium)
        Pick(pages.sites_currency, CURRENCIES, currency, Modifier.fillMaxWidth()) { currency = it }
        Labelled(pages.sites_eachLimit, each, { each = it }, pages.sites_noLimit, KeyboardType.Decimal)
        Labelled(pages.sites_dayLimit, day, { day = it }, pages.sites_noLimit, KeyboardType.Decimal)
        Say(pages.sites_limitNote, size = LetterSizes.s13, color = LocalColors.current.muted)
        if (card != null) Button(pages.sites_forgetCard, { forgetting = true }, look = Look.Danger)
        val ready = holder.isNotBlank() && expiry.isNotBlank() && (!needsNumber || digits.isNotEmpty())
        Submit(pages.sites_keepIt, ::save, enabled = ready && !keeping.busy)
    }
    if (forgetting) {
        Confirm(Icons.trash, pages.sites_forgetCardTitle, pages.sites_forgetCardText, pages.sites_forgetCard, {
            keeping.change(KeptCommands.removeCard()) { onClose() }
        }, { forgetting = false })
    }
}

/** Each hidden word is shown only when asked for. */
@Composable
private fun HiddenSheet(
    activity: MainActivity,
    keeping: Keeping,
    hidden: List<String>,
    onClose: () -> Unit,
) {
    val pages = pageWords()
    var word by remember { mutableStateOf("") }
    var looked by remember { mutableStateOf("") }
    Secret(activity)
    Sheet(pages.sites_hiddenWords, onClose) {
        Failure(keeping.failure)
        Say(pages.sites_hiddenNote, size = LetterSizes.s13, color = LocalColors.current.muted)
        Labelled(pages.sites_wordToHide, word, { word = it.take(WORD_MOST) })
        hidden.forEachIndexed { at, one ->
            Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(4.dp), Alignment.CenterVertically) {
                val shown = looked == one
                Row(Modifier.weight(1f)) { Entry(if (shown) one else "••••", pages.sites_hiddenOne(at + 1)) }
                Button(if (shown) pages.sites_cover else pages.sites_look, { looked = if (shown) "" else one }, look = Look.Quiet)
                val unhide = { keeping.change(KeptCommands.setHiddenWord(one, false)) }
                Button(pages.sites_unhide, unhide, look = Look.Quiet, enabled = !keeping.busy)
            }
        }
        Submit(
            pages.sites_hide,
            { keeping.change(KeptCommands.setHiddenWord(word, true)) { word = "" } },
            Modifier.testTag("hideWord"),
            enabled = word.isNotBlank() && !keeping.busy,
        )
    }
}
