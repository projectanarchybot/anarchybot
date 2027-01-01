// What was meant by a quick note, by rules of ours and no AI: an amount, a day, a list. What no rule reads
// becomes a reminder without a date, so that nothing is ever lost. The rules of web/src/things/understand.ts.
import Foundation

public enum Understood: Equatable, Sendable {
    case paid(Paid)
    case entries([String], list: String?)
    case reminder(String, day: String?)

    public struct Paid: Equatable, Sendable {
        /// `expense` or `bill`.
        public var kind: String
        public var title: String
        public var cents: Int64
        public var currency: String
        public var day: String?
        public var category: String?
    }
}

private struct Rules {
    let spent: String
    let bill: String
    let currencyWords: String
    /// The words that say a day by themselves, with how far from today; the longer ones first.
    let days: [(String, Int)]
    let inDays: String
    let dayOfMonth: String
    let weekdays: [String]
    /// Words that lead to the day or the amount and are no part of the title.
    let filler: String
    let remind: String
    let buy: String
    let toList: String
    let categories: [(String, String)]
}

/// Letters with accents are letters too, so the bounds of a word are told by hand.
private func word(_ alternatives: String) -> String { "(?<!\\p{L})(?:\(alternatives))(?!\\p{L})" }

private let portuguese = Rules(
    spent: word("paguei|gastei|comprei|gasto"),
    bill: word("conta|boleto|fatura|vence|vencimento|pagar"),
    currencyWords: word("reais|real"),
    days: [(word("anteontem"), -2), (word("ontem"), -1), (word("amanhã|amanha"), 1), (word("hoje"), 0)],
    inDays: "(?<!\\p{L})em (\\d{1,2}) dias?(?!\\p{L})",
    dayOfMonth: "(?<!\\p{L})(?:no )?dia (\\d{1,2})(?!\\p{L}|\\d)",
    weekdays: ["domingo", "segunda", "terça", "quarta", "quinta", "sexta", "sábado"],
    filler: word("paguei|gastei|comprei|gasto|vence|vencimento|de|da|do|no|na|em|com|para|pra|o|a|um|uma|feira"),
    remind: "^(?:me )?(?:lembrar|lembra|lembre)(?: de| que)? ",
    buy: "^(?:comprar|compra) ",
    toList: "[\\s,]+(?:na|para a|pra) lista(?: de)?\\s*([\\p{L}\\d ]*)$",
    categories: [
        ("market", word("mercado|supermercado|feira|padaria|açougue")),
        ("home", word("aluguel|luz|água|agua|internet|condomínio|gás")),
        (
            "transport",
            word(
                "combustível|combustivel|gasolina|etanol|uber|táxi|taxi|ônibus|onibus|metrô|"
                    + "estacionamento|pedágio")
        ),
        ("eating", word("restaurante|lanche|almoço|almoco|jantar|pizza|café|cafe|bar")),
        ("health", word("farmácia|farmacia|remédio|remedio|médico|medico|dentista|exame")),
    ])

private let english = Rules(
    spent: word("paid|spent|bought"),
    bill: word("bill|invoice|due|pay"),
    currencyWords: word("dollars?|bucks?"),
    days: [(word("the day before yesterday"), -2), (word("yesterday"), -1), (word("tomorrow"), 1), (word("today"), 0)],
    inDays: "(?<!\\p{L})in (\\d{1,2}) days?(?!\\p{L})",
    dayOfMonth: "(?<!\\p{L})(?:on )?the (\\d{1,2})(?:st|nd|rd|th)(?!\\p{L})",
    weekdays: ["sunday", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday"],
    filler: word("paid|spent|bought|due|of|on|for|at|the|a|an|in|with"),
    remind: "^remind me (?:to |that )?",
    buy: "^(?:buy|get) ",
    toList: "[\\s,]+(?:to|on) (?:the |my )?([\\p{L}\\d ]*?)\\s*list$",
    categories: [
        ("market", word("groceries|grocery|supermarket|bakery")),
        ("home", word("rent|power|electricity|water|internet")),
        ("transport", word("fuel|gas|petrol|uber|taxi|bus|metro|parking|toll")),
        ("eating", word("restaurant|lunch|dinner|pizza|coffee|bar")),
        ("health", word("pharmacy|medicine|doctor|dentist|exam")),
    ])

private func rules(_ language: String) -> Rules { language.hasPrefix("pt") ? portuguese : english }

private let currencies = [("R\\$", "BRL"), ("US\\$|\\$", "USD"), ("€", "EUR")]
private let amountWritten = "(?:R\\$|US\\$|\\$|€)\\s?\\d[\\d.,]*|\\d[\\d.,]*(?:\\s?(?:€|R\\$))?"
private let slashDay = "(?<!\\d)(\\d{1,2})/(\\d{1,2})(?!\\d)"
private let endMarks = "[,;.!]+(?=\\s|$)"
private let adding = "^(?:add|adicionar|põe|pôr|anotar) "

private struct Match {
    let range: Range<String.Index>
    let groups: [String]
}

private func matches(_ pattern: String, in text: String) -> [Match] {
    guard let expression = try? NSRegularExpression(pattern: pattern, options: .caseInsensitive) else { return [] }
    return expression.matches(in: text, range: NSRange(text.startIndex..., in: text)).compactMap { found in
        guard let range = Range(found.range, in: text) else { return nil }
        let groups = (1..<found.numberOfRanges).map { at in
            Range(found.range(at: at), in: text).map { String(text[$0]) } ?? ""
        }
        return Match(range: range, groups: groups)
    }
}

private func first(_ pattern: String, in text: String) -> Match? { matches(pattern, in: text).first }

private func replacing(_ pattern: String, in text: String, with other: String) -> String {
    guard let match = first(pattern, in: text) else { return text }
    return text.replacingCharacters(in: match.range, with: other)
}

private func capitalized(_ words: String) -> String { words.prefix(1).uppercased() + words.dropFirst() }

/// The day so many months or years from another.
private func moved(_ day: String, _ part: Calendar.Component, _ count: Int) -> String {
    guard let start = Days.date(day), let other = Days.calendar().date(byAdding: part, value: count, to: start)
    else { return day }
    return Days.text(other)
}

/// The day said, and the words without it. A weekday or a day of the month points back for what was spent
/// and ahead for what is still to come.
private func dayIn(_ text: String, _ rules: Rules, _ today: String, past: Bool) -> (day: String?, rest: String) {
    for (pattern, count) in rules.days where first(pattern, in: text) != nil {
        return (Days.adding(count, to: today), replacing(pattern, in: text, with: " "))
    }
    if let later = first(rules.inDays, in: text), let count = Int(later.groups[0]) {
        return (Days.adding(count, to: today), text.replacingCharacters(in: later.range, with: " "))
    }
    let year = today.prefix(4)
    let dayToday = Int(today.suffix(2)) ?? 1
    // A day past the end of its month runs into the next one.
    func said(_ month: Int, _ day: Int) -> String {
        Days.date("\(year)-\(month)-\(day)").map { Days.text($0) } ?? today
    }
    if let slash = first(slashDay, in: text), let day = Int(slash.groups[0]), let month = Int(slash.groups[1]) {
        var at = said(month, day)
        if !past && at < today { at = moved(at, .year, 1) }
        return (at, text.replacingCharacters(in: slash.range, with: " "))
    }
    if let ofMonth = first(rules.dayOfMonth, in: text), let day = Int(ofMonth.groups[0]) {
        var at = said(Int(today.dropFirst(5).prefix(2)) ?? 1, day)
        let dayAt = Int(at.suffix(2)) ?? 1
        if !past && dayAt < dayToday { at = moved(at, .month, 1) }
        if past && dayAt > dayToday { at = moved(at, .month, -1) }
        return (at, text.replacingCharacters(in: ofMonth.range, with: " "))
    }
    for (index, name) in rules.weekdays.enumerated() {
        guard let match = first(word("\(name)(?:-feira)?"), in: text) else { continue }
        // Sunday is 0, as the list begins with it.
        let ahead = (index - Days.weekday(today) % 7 + 7) % 7
        let count = past ? (ahead == 0 ? 0 : ahead - 7) : (ahead == 0 ? 7 : ahead)
        return (Days.adding(count, to: today), text.replacingCharacters(in: match.range, with: " "))
    }
    return (nil, text)
}

/// What is left once the words that only join the rest are gone from both ends.
private func titleIn(_ text: String, _ rules: Rules) -> String {
    let clean = text.replacingOccurrences(of: endMarks, with: " ", options: .regularExpression)
    var words = clean.split(whereSeparator: \.isWhitespace).map(String.init)[...]
    func filler(_ one: String) -> Bool { first(rules.filler, in: one)?.range == one.startIndex..<one.endIndex }
    while let one = words.first, filler(one) { words.removeFirst() }
    while let one = words.last, filler(one) { words.removeLast() }
    return capitalized(words.joined(separator: " "))
}

private func listNamed(_ written: String, _ lists: [String]) -> String? {
    let trimmed = written.trimmingCharacters(in: .whitespaces)
    let wanted = trimmed.lowercased()
    if wanted.isEmpty { return nil }
    return lists.first { $0.lowercased() == wanted }
        ?? lists.first { $0.lowercased().contains(wanted) }
        ?? capitalized(trimmed)
}

/// `today` is a day as the things keep it.
public func understand(_ typed: String, language: String, today: String, lists: [String] = []) -> Understood {
    let rules = rules(language)
    let text = typed.trimmingCharacters(in: .whitespacesAndNewlines)

    let toList = first(rules.toList, in: text)
    if toList != nil || first(rules.buy, in: text) != nil {
        let unlisted = replacing(rules.toList, in: text, with: "")
        let without = replacing(adding, in: replacing(rules.buy, in: unlisted, with: ""), with: "")
        let titles = splitMany(without, language: language).map(capitalized)
        if !titles.isEmpty {
            return .entries(titles, list: toList.flatMap { listNamed($0.groups[0], lists) })
        }
    }

    let spent = first(rules.spent, in: text) != nil
    let owed = !spent && first(rules.bill, in: text) != nil
    func hasCurrency(_ words: String) -> Bool {
        currencies.contains { first($0.0, in: words) != nil } || first(rules.currencyWords, in: words) != nil
    }
    // What was paid happened; a bill and what is to be remembered are still to come.
    let dated = dayIn(text, rules, today, past: spent || (!owed && hasCurrency(text)))
    if let amount = first(amountWritten, in: dated.rest), spent || owed || hasCurrency(dated.rest) {
        let written = String(dated.rest[amount.range])
        if let cents = centsOf(written), cents > 0 {
            let currency = currencies.first { first($0.0, in: written) != nil }?.1 ?? homeCurrency(language)
            let without = dated.rest.replacingCharacters(in: amount.range, with: " ")
            let title = titleIn(
                without.replacingOccurrences(
                    of: rules.currencyWords, with: " ", options: [.regularExpression, .caseInsensitive]),
                rules)
            return .paid(
                Understood.Paid(
                    kind: owed ? "bill" : "expense", title: title.isEmpty ? capitalized(text) : title, cents: cents,
                    currency: currency, day: dated.day ?? (owed ? nil : today),
                    category: rules.categories.first { first($0.1, in: title) != nil }?.0))
        }
    }

    let reminder = titleIn(replacing(rules.remind, in: dated.rest, with: ""), rules)
    return .reminder(reminder.isEmpty ? capitalized(text) : reminder, day: dated.day)
}

extension Understood.Paid {
    /// What was paid or is owed, as it is read back.
    public func amountSaid(_ words: any Words) -> String {
        words.price(Amount(cents: cents, currency: currency))
    }
}
