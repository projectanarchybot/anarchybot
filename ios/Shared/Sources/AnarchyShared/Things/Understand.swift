// What was meant by a quick note, by rules of ours and no AI: an amount, a day, a list. What no rule
// reads becomes a reminder without a date, so that nothing is ever lost. The rules of
// web/src/things/understand.ts.
import Foundation

public enum Understood: Equatable, Sendable {
    /// `expense` or `bill`.
    case paid(kind: String, title: String, cents: Int64, currency: String, day: String?, category: String?)
    case entries(titles: [String], list: String?)
    case reminder(title: String, day: String?)

    public var kind: String {
        switch self {
        case .paid(let kind, _, _, _, _, _): kind
        case .entries: "entry"
        case .reminder: "reminder"
        }
    }

    /// What `saveItem` is given, one for each thing meant. `list` is where entries go and `category` names
    /// the one of an expense.
    public func things(list: String, everybody: Bool, category: (String) -> String?) -> [[String: Value]] {
        func thing(_ title: String, _ more: [String: Value]) -> [String: Value] {
            more.merging(["id": .text(newId()), "version": .number(0), "kind": .text(kind), "title": .text(title)]) {
                _, ours in ours
            }
        }
        switch self {
        case .entries(let titles, _):
            return titles.map { thing($0, ["list": .text(list), "everybody": .flag(everybody)]) }
        case .reminder(let title, let day):
            return [thing(title, day.map { ["date": .text($0)] } ?? [:])]
        case .paid(let kind, let title, let cents, let currency, let day, let key):
            var data: [String: Value] = ["amount": .object(["cents": .number(cents), "currency": .text(currency)])]
            if kind == "expense" {
                data["from"] = "written"
                data["category"] = key.flatMap(category).map(Value.text)
            }
            var more: [String: Value] = ["data": .object(data)]
            more["date"] = day.map(Value.text)
            return [thing(title, more)]
        }
    }
}

/// A pattern of ICU, which looks behind, as Swift's own does not.
private struct Pattern: @unchecked Sendable {
    // Never changed once made, and NSRegularExpression may be used from any thread.
    let found: NSRegularExpression

    init(_ source: String) {
        // The patterns are written here and read by the tests, so one that does not parse never ships.
        found = try! NSRegularExpression(pattern: source, options: .caseInsensitive)
    }

    /// The first place it matches, each of its groups as text.
    func first(_ text: String) -> (range: Range<String.Index>, groups: [String])? {
        guard let match = found.firstMatch(in: text, range: NSRange(text.startIndex..., in: text)),
            let range = Range(match.range, in: text)
        else { return nil }
        let groups = (0..<match.numberOfRanges).map { at in
            Range(match.range(at: at), in: text).map { String(text[$0]) } ?? ""
        }
        return (range, groups)
    }

    func matches(_ text: String) -> Bool { first(text) != nil }

    /// With its first match, if any, put as `other`.
    func replacingFirst(_ text: String, with other: String) -> String {
        guard let match = first(text) else { return text }
        return text.replacingCharacters(in: match.range, with: other)
    }

    func replacingAll(_ text: String, with other: String) -> String {
        found.stringByReplacingMatches(
            in: text, range: NSRange(text.startIndex..., in: text), withTemplate: other)
    }
}

/// Letters with accents are letters too, so the bounds of a word are told by hand.
private func word(_ alternatives: String) -> Pattern {
    Pattern("(?<!\\p{L})(?:\(alternatives))(?!\\p{L})")
}

private struct Rules: Sendable {
    let spent, bill, currencyWords, today, tomorrow, yesterday, beforeYesterday, inDays, dayOfMonth: Pattern
    /// From Sunday.
    let weekdays: [String]
    /// Words that lead to the day or the amount and are no part of the title.
    let filler, remind, buy, toList: Pattern
    let categories: [(key: String, words: Pattern)]
}

private let portuguese = Rules(
    spent: word("paguei|gastei|comprei|gasto"),
    bill: word("conta|boleto|fatura|vence|vencimento|pagar"),
    currencyWords: word("reais|real"),
    today: word("hoje"),
    tomorrow: word("amanhã|amanha"),
    yesterday: word("ontem"),
    beforeYesterday: word("anteontem"),
    inDays: Pattern("(?<!\\p{L})em (\\d{1,2}) dias?(?!\\p{L})"),
    dayOfMonth: Pattern("(?<!\\p{L})(?:no )?dia (\\d{1,2})(?!\\p{L}|\\d)"),
    weekdays: ["domingo", "segunda", "terça", "quarta", "quinta", "sexta", "sábado"],
    filler: word("paguei|gastei|comprei|gasto|vence|vencimento|de|da|do|no|na|em|com|para|pra|o|a|um|uma|feira"),
    remind: Pattern("^(?:me )?(?:lembrar|lembra|lembre)(?: de| que)? "),
    buy: Pattern("^(?:comprar|compra) "),
    toList: Pattern("[\\s,]+(?:na|para a|pra) lista(?: de)?\\s*([\\p{L}\\d ]*)$"),
    categories: [
        ("market", word("mercado|supermercado|feira|padaria|açougue")),
        ("home", word("aluguel|luz|água|agua|internet|condomínio|gás")),
        (
            "transport",
            word(
                "combustível|combustivel|gasolina|etanol|uber|táxi|taxi|"
                    + "ônibus|onibus|metrô|estacionamento|pedágio")
        ),
        ("eating", word("restaurante|lanche|almoço|almoco|jantar|pizza|café|cafe|bar")),
        ("health", word("farmácia|farmacia|remédio|remedio|médico|medico|dentista|exame")),
    ])

private let english = Rules(
    spent: word("paid|spent|bought"),
    bill: word("bill|invoice|due|pay"),
    currencyWords: word("dollars?|bucks?"),
    today: word("today"),
    tomorrow: word("tomorrow"),
    yesterday: word("yesterday"),
    beforeYesterday: word("the day before yesterday"),
    inDays: Pattern("(?<!\\p{L})in (\\d{1,2}) days?(?!\\p{L})"),
    dayOfMonth: Pattern("(?<!\\p{L})(?:on )?the (\\d{1,2})(?:st|nd|rd|th)(?!\\p{L})"),
    weekdays: ["sunday", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday"],
    filler: word("paid|spent|bought|due|of|on|for|at|the|a|an|in|with"),
    remind: Pattern("^remind me (?:to |that )?"),
    buy: Pattern("^(?:buy|get) "),
    toList: Pattern("[\\s,]+(?:to|on) (?:the |my )?([\\p{L}\\d ]*?)\\s*list$"),
    categories: [
        ("market", word("groceries|grocery|supermarket|bakery")),
        ("home", word("rent|power|electricity|water|internet")),
        ("transport", word("fuel|gas|petrol|uber|taxi|bus|metro|parking|toll")),
        ("eating", word("restaurant|lunch|dinner|pizza|coffee|bar")),
        ("health", word("pharmacy|medicine|doctor|dentist|exam")),
    ])

private func rulesOf(_ language: String) -> Rules { language.hasPrefix("pt") ? portuguese : english }

private let currencies: [(mark: Pattern, code: String)] = [
    (Pattern("R\\$"), "BRL"), (Pattern("US\\$|\\$"), "USD"), (Pattern("€"), "EUR"),
]
private let amountSaid = Pattern("(?:R\\$|US\\$|\\$|€)\\s?\\d[\\d.,]*|\\d[\\d.,]*(?:\\s?(?:€|R\\$))?")
private let slash = Pattern("(?<!\\d)(\\d{1,2})/(\\d{1,2})(?!\\d)")
private let endMarks = Pattern("[,;.!]+(?=\\s|$)")
private let addSaid = Pattern("^(?:add|adicionar|põe|pôr|anotar) ")
/// The day `day` of the month `month` of the year of `from`: one past the end runs into the next month.
private func dayAt(_ day: Int, month: Int, of from: String, _ calendar: Calendar) -> String {
    let year = Int(from.prefix(4)) ?? 0
    let parts = DateComponents(year: year, month: month, day: day)
    return Days.calendar(calendar).date(from: parts).map { Days.text($0, calendar) } ?? from
}

private func adding(_ part: Calendar.Component, _ count: Int, to day: String, _ calendar: Calendar) -> String {
    guard let start = Days.date(day, calendar),
        let other = Days.calendar(calendar).date(byAdding: part, value: count, to: start)
    else { return day }
    return Days.text(other, calendar)
}

/// The day said, and the words without it. A weekday or a day of the month points back for what was
/// spent and ahead for what is still to come.
private func dayIn(_ text: String, _ rules: Rules, _ today: String, past: Bool, _ calendar: Calendar)
    -> (day: String?, rest: String)
{
    let said = [(rules.beforeYesterday, -2), (rules.yesterday, -1), (rules.tomorrow, 1), (rules.today, 0)]
    for (pattern, days) in said where pattern.matches(text) {
        return (Days.adding(days, to: today, calendar), pattern.replacingFirst(text, with: " "))
    }
    if let later = rules.inDays.first(text), let days = Int(later.groups[1]) {
        return (Days.adding(days, to: today, calendar), rules.inDays.replacingFirst(text, with: " "))
    }
    if let written = slash.first(text), let number = Int(written.groups[1]), let month = Int(written.groups[2]) {
        var at = dayAt(number, month: month, of: today, calendar)
        if !past && at < today { at = adding(.year, 1, to: at, calendar) }
        return (at, text.replacingCharacters(in: written.range, with: " "))
    }
    let monthDay = { (day: String) in Int(day.suffix(2)) ?? 0 }
    if let ofMonth = rules.dayOfMonth.first(text), let number = Int(ofMonth.groups[1]) {
        var at = dayAt(number, month: Int(today.dropFirst(5).prefix(2)) ?? 1, of: today, calendar)
        if !past && monthDay(at) < monthDay(today) { at = adding(.month, 1, to: at, calendar) }
        if past && monthDay(at) > monthDay(today) { at = adding(.month, -1, to: at, calendar) }
        return (at, rules.dayOfMonth.replacingFirst(text, with: " "))
    }
    for (index, name) in rules.weekdays.enumerated() {
        let pattern = word("\(name)(?:-feira)?")
        guard pattern.matches(text) else { continue }
        // Sunday is 0, as the list begins with it.
        let ahead = (index - Days.weekday(today, calendar) % 7 + 7) % 7
        let days = past ? (ahead == 0 ? 0 : ahead - 7) : (ahead == 0 ? 7 : ahead)
        return (Days.adding(days, to: today, calendar), pattern.replacingFirst(text, with: " "))
    }
    return (nil, text)
}

private func capitalized(_ words: String) -> String {
    words.prefix(1).uppercased() + words.dropFirst()
}

/// What is left once the words that only join the rest are gone from both ends.
private func titleIn(_ text: String, _ rules: Rules) -> String {
    var words = endMarks.replacingAll(text, with: " ").split(whereSeparator: \.isWhitespace).map(String.init)
    func filler(_ one: String) -> Bool { rules.filler.first(one)?.range == one.startIndex..<one.endIndex }
    while let first = words.first, filler(first) { words.removeFirst() }
    while let last = words.last, filler(last) { words.removeLast() }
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

public func understand(
    _ typed: String, language: String, today: String, lists: [String] = [], calendar: Calendar = .current
) -> Understood {
    let rules = rulesOf(language)
    let text = typed.trimmingCharacters(in: .whitespacesAndNewlines)

    let toList = rules.toList.first(text)
    if toList != nil || rules.buy.matches(text) {
        let without = addSaid.replacingFirst(
            rules.buy.replacingFirst(rules.toList.replacingFirst(text, with: ""), with: ""), with: "")
        let titles = splitMany(without, language: language).map(capitalized)
        if !titles.isEmpty { return .entries(titles: titles, list: toList.flatMap { listNamed($0.groups[1], lists) }) }
    }

    let spent = rules.spent.matches(text)
    let owed = !spent && rules.bill.matches(text)
    func hasCurrency(_ words: String) -> Bool {
        currencies.contains { $0.mark.matches(words) } || rules.currencyWords.matches(words)
    }
    // What was paid happened; a bill and what is to be remembered are still to come.
    let dated = dayIn(text, rules, today, past: spent || (!owed && hasCurrency(text)), calendar)
    if let amount = amountSaid.first(dated.rest)?.groups[0], spent || owed || hasCurrency(dated.rest),
        let cents = centsOf(amount), cents > 0
    {
        let currency = currencies.first { $0.mark.matches(amount) }?.code ?? homeCurrency(language)
        let without = amountSaid.replacingFirst(dated.rest, with: " ")
        let title = titleIn(rules.currencyWords.replacingAll(without, with: " "), rules)
        return .paid(
            kind: owed ? "bill" : "expense", title: title.isEmpty ? capitalized(text) : title, cents: cents,
            currency: currency, day: dated.day ?? (owed ? nil : today),
            category: rules.categories.first { $0.words.matches(title) }?.key)
    }

    let reminder = titleIn(rules.remind.replacingFirst(dated.rest, with: ""), rules)
    return .reminder(title: reminder.isEmpty ? capitalized(text) : reminder, day: dated.day)
}
