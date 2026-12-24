// What was meant by a quick note, by rules of ours and no AI: an amount, a day, a list. What no rule
// reads becomes a reminder without a date, so that nothing is ever lost. The rules of
// web/src/things/understand.ts.
package anarchy.shared.things

import java.time.LocalDate

sealed interface Understood {
    data class Paid(
        /** `expense` or `bill`. */
        val kind: String,
        val title: String,
        val cents: Long,
        val currency: String,
        val day: LocalDate?,
        val category: String?,
    ) : Understood

    data class Entries(
        val titles: List<String>,
        val list: String?,
    ) : Understood

    data class Reminder(
        val title: String,
        val day: LocalDate?,
    ) : Understood
}

private class Rules(
    val spent: Regex,
    val bill: Regex,
    val currencyWords: Regex,
    val today: Regex,
    val tomorrow: Regex,
    val yesterday: Regex,
    val beforeYesterday: Regex,
    val inDays: Regex,
    val dayOfMonth: Regex,
    val weekdays: List<String>,
    /** Words that lead to the day or the amount and are no part of the title. */
    val filler: Regex,
    val remind: Regex,
    val buy: Regex,
    val toList: Regex,
    val and: Regex,
    val categories: Map<String, Regex>,
)

private fun pattern(source: String) = Regex(source, RegexOption.IGNORE_CASE)

/** Letters with accents are letters too, so the bounds of a word are told by hand. */
private fun word(alternatives: String) = pattern("(?<!\\p{L})(?:$alternatives)(?!\\p{L})")

private val PORTUGUESE =
    Rules(
        spent = word("paguei|gastei|comprei|gasto"),
        bill = word("conta|boleto|fatura|vence|vencimento|pagar"),
        currencyWords = word("reais|real"),
        today = word("hoje"),
        tomorrow = word("amanhã|amanha"),
        yesterday = word("ontem"),
        beforeYesterday = word("anteontem"),
        inDays = pattern("(?<!\\p{L})em (\\d{1,2}) dias?(?!\\p{L})"),
        dayOfMonth = pattern("(?<!\\p{L})(?:no )?dia (\\d{1,2})(?!\\p{L}|\\d)"),
        weekdays = listOf("domingo", "segunda", "terça", "quarta", "quinta", "sexta", "sábado"),
        filler = word("paguei|gastei|comprei|gasto|vence|vencimento|de|da|do|no|na|em|com|para|pra|o|a|um|uma|feira"),
        remind = pattern("^(?:me )?(?:lembrar|lembra|lembre)(?: de| que)? "),
        buy = pattern("^(?:comprar|compra) "),
        toList = pattern("[\\s,]+(?:na|para a|pra) lista(?: de)?\\s*([\\p{L}\\d ]*)$"),
        and = pattern(" e "),
        categories =
            mapOf(
                "market" to word("mercado|supermercado|feira|padaria|açougue"),
                "home" to word("aluguel|luz|água|agua|internet|condomínio|gás"),
                "transport" to
                    word("combustível|combustivel|gasolina|etanol|uber|táxi|taxi|ônibus|onibus|metrô|estacionamento|pedágio"),
                "eating" to word("restaurante|lanche|almoço|almoco|jantar|pizza|café|cafe|bar"),
                "health" to word("farmácia|farmacia|remédio|remedio|médico|medico|dentista|exame"),
            ),
    )

private val ENGLISH =
    Rules(
        spent = word("paid|spent|bought"),
        bill = word("bill|invoice|due|pay"),
        currencyWords = word("dollars?|bucks?"),
        today = word("today"),
        tomorrow = word("tomorrow"),
        yesterday = word("yesterday"),
        beforeYesterday = word("the day before yesterday"),
        inDays = pattern("(?<!\\p{L})in (\\d{1,2}) days?(?!\\p{L})"),
        dayOfMonth = pattern("(?<!\\p{L})(?:on )?the (\\d{1,2})(?:st|nd|rd|th)(?!\\p{L})"),
        weekdays = listOf("sunday", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday"),
        filler = word("paid|spent|bought|due|of|on|for|at|the|a|an|in|with"),
        remind = pattern("^remind me (?:to |that )?"),
        buy = pattern("^(?:buy|get) "),
        toList = pattern("[\\s,]+(?:to|on) (?:the |my )?([\\p{L}\\d ]*?)\\s*list$"),
        and = pattern(" and "),
        categories =
            mapOf(
                "market" to word("groceries|grocery|supermarket|bakery"),
                "home" to word("rent|power|electricity|water|internet"),
                "transport" to word("fuel|gas|petrol|uber|taxi|bus|metro|parking|toll"),
                "eating" to word("restaurant|lunch|dinner|pizza|coffee|bar"),
                "health" to word("pharmacy|medicine|doctor|dentist|exam"),
            ),
    )

private fun rulesOf(language: String) = if (language.startsWith("pt")) PORTUGUESE else ENGLISH

private val CURRENCIES =
    listOf(
        pattern("R\\$") to "BRL",
        pattern("US\\$|\\$") to "USD",
        pattern("€") to "EUR",
    )

private val AMOUNT = pattern("(?:R\\$|US\\$|\\$|€)\\s?\\d[\\d.,]*|\\d[\\d.,]*(?:\\s?(?:€|R\\$))?")
private val SLASH = Regex("(?<!\\d)(\\d{1,2})/(\\d{1,2})(?!\\d)")
private val END_MARKS = Regex("[,;.!]+(?=\\s|$)")
private val SPACES = Regex("\\s+")
private val SEPARATORS = Regex("[,;\\n]")
private val ADD = pattern("^(?:add|adicionar|põe|pôr|anotar) ")
private val QUANTITY =
    pattern(
        "^(\\d+(?:[.,]\\d+)?\\s*(?:pacotes?|packs?|litros?|l|kg|g|un|unidades?|caixas?|boxes?|latas?|cans?|garrafas?|" +
            "bottles?|dúzias?|dozen)?)\\s+(?:de |of )?(.+)$",
    )

private class Dated(
    val day: LocalDate?,
    val rest: String,
)

private fun LocalDate.atDay(
    month: Int,
    day: Int,
): LocalDate = withMonth(1).withDayOfMonth(1).plusMonths(month - 1L).plusDays(day - 1L)

/**
 * The day said, and the words without it. A weekday or a day of the month points back for what was
 * spent and ahead for what is still to come.
 */
private fun dayIn(
    text: String,
    rules: Rules,
    now: LocalDate,
    past: Boolean,
): Dated {
    fun found(
        pattern: Regex,
        days: Long,
    ) = if (pattern.containsMatchIn(text)) Dated(now.plusDays(days), pattern.replaceFirst(text, " ")) else null
    val said =
        found(rules.beforeYesterday, -2) ?: found(rules.yesterday, -1) ?: found(rules.tomorrow, 1) ?: found(rules.today, 0)
    if (said != null) return said
    val later = rules.inDays.find(text)
    if (later != null) return Dated(now.plusDays(later.groupValues[1].toLong()), rules.inDays.replaceFirst(text, " "))
    val slash = SLASH.find(text)
    if (slash != null) {
        var at = now.atDay(slash.groupValues[2].toInt(), slash.groupValues[1].toInt())
        if (!past && at.isBefore(now)) at = at.plusYears(1)
        return Dated(at, text.replaceFirst(slash.value, " "))
    }
    val ofMonth = rules.dayOfMonth.find(text)
    if (ofMonth != null) {
        var at = now.atDay(now.monthValue, ofMonth.groupValues[1].toInt())
        if (!past && at.dayOfMonth < now.dayOfMonth) at = at.plusMonths(1)
        if (past && at.dayOfMonth > now.dayOfMonth) at = at.minusMonths(1)
        return Dated(at, rules.dayOfMonth.replaceFirst(text, " "))
    }
    rules.weekdays.forEachIndexed { index, name ->
        val pattern = pattern("(?<!\\p{L})$name(?:-feira)?(?!\\p{L})")
        if (!pattern.containsMatchIn(text)) return@forEachIndexed
        // Sunday is 0, as the list begins with it.
        val ahead = (index - now.dayOfWeek.value % 7 + 7) % 7
        val days = if (past) (if (ahead == 0) 0 else ahead - 7) else (if (ahead == 0) 7 else ahead)
        return Dated(now.plusDays(days.toLong()), pattern.replaceFirst(text, " "))
    }
    return Dated(null, text)
}

private fun capitalized(words: String): String = words.replaceFirstChar(Char::titlecase)

/** What is left once the words that only join the rest are gone from both ends. */
private fun titleIn(
    text: String,
    rules: Rules,
): String {
    val words =
        ArrayDeque(
            END_MARKS
                .replace(text, " ")
                .split(SPACES)
                .filter { it.isNotEmpty() },
        )

    fun filler(one: String) = rules.filler.containsMatchIn(one) && rules.filler.replaceFirst(one, "").isEmpty()
    while (words.isNotEmpty() && filler(words.first())) words.removeFirst()
    while (words.isNotEmpty() && filler(words.last())) words.removeLast()
    return capitalized(words.joinToString(" "))
}

/** "café, ovos e pão" as the things meant. */
fun splitMany(
    text: String,
    language: String,
): List<String> =
    text
        .split(SEPARATORS)
        .flatMap { it.split(rulesOf(language).and) }
        .map { it.trim() }
        .filter { it.isNotEmpty() }

/** "2 pacotes de café": of what, and how much. */
fun quantityOf(text: String): Pair<String, String?> {
    val found = QUANTITY.find(text) ?: return capitalized(text) to null
    return capitalized(found.groupValues[2]) to found.groupValues[1].trim()
}

private fun listNamed(
    written: String,
    lists: List<String>,
): String? {
    val wanted = written.trim().lowercase()
    if (wanted.isEmpty()) return null
    return lists.find { it.lowercase() == wanted }
        ?: lists.find { wanted in it.lowercase() }
        ?: capitalized(written.trim())
}

fun understand(
    typed: String,
    language: String,
    now: LocalDate,
    lists: List<String> = emptyList(),
): Understood {
    val rules = rulesOf(language)
    val text = typed.trim()

    val toList = rules.toList.find(text)
    if (toList != null || rules.buy.containsMatchIn(text)) {
        val without = ADD.replaceFirst(rules.buy.replaceFirst(rules.toList.replaceFirst(text, ""), ""), "")
        val titles = splitMany(without, language).map(::capitalized)
        if (titles.isNotEmpty()) return Understood.Entries(titles, toList?.let { listNamed(it.groupValues[1], lists) })
    }

    val spent = rules.spent.containsMatchIn(text)
    val owed = !spent && rules.bill.containsMatchIn(text)

    fun hasCurrency(words: String) = CURRENCIES.any { it.first.containsMatchIn(words) } || rules.currencyWords.containsMatchIn(words)
    // What was paid happened; a bill and what is to be remembered are still to come.
    val dated = dayIn(text, rules, now, spent || (!owed && hasCurrency(text)))
    val amount = AMOUNT.find(dated.rest)
    if (amount != null && (spent || owed || hasCurrency(dated.rest))) {
        val value = centsOf(amount.value)
        if (value != null && value > 0) {
            val currency = CURRENCIES.find { it.first.containsMatchIn(amount.value) }?.second ?: homeCurrency(language)
            val title = titleIn(rules.currencyWords.replace(dated.rest.replaceFirst(amount.value, " "), " "), rules)
            return Understood.Paid(
                kind = if (owed) "bill" else "expense",
                title = title.ifEmpty { capitalized(text) },
                cents = value,
                currency = currency,
                day = dated.day ?: if (owed) null else now,
                category =
                    rules.categories.entries
                        .find { it.value.containsMatchIn(title) }
                        ?.key,
            )
        }
    }

    val reminder = titleIn(rules.remind.replaceFirst(dated.rest, ""), rules)
    return Understood.Reminder(reminder.ifEmpty { capitalized(text) }, dated.day)
}
