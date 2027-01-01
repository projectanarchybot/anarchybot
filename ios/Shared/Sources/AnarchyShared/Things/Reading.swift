// What the things say of a day: the doses, the days of a habit, what the menu of the week lacks and what
// comes next. The same rules of the pages of the web (web/src/things), as on Android (Reading.kt).
import Foundation

private let menuDays = 7

extension Item {
    public func field(_ name: String) -> String { data[name]?.string ?? "" }

    private func texts(_ name: String) -> [String] { data[name]?.items.compactMap(\.string) ?? [] }

    public var marks: [String] { texts("marks") }

    public var ingredients: [String] { texts("ingredients") }

    public var amount: Amount? {
        guard case .number(let cents)? = data["amount"]?["cents"] else { return nil }
        return Amount(cents: cents, currency: data["amount"]?["currency"]?.string ?? "")
    }

    /// The times of day of a medicine, each with whether today's was marked.
    public func doses(_ today: String) -> [Dose] {
        texts("times").sorted().map { Dose(time: $0, taken: marks.contains("\(today) \($0)")) }
    }

    /// The times of a habit since `monday`.
    public func doneSince(_ monday: String) -> Int {
        marks.filter { String($0.prefix(10)) >= monday }.count
    }

    public var timesAWeek: Int {
        if case .number(let times)? = data["per_week"] { Int(times) } else { 1 }
    }
}

/// A value in cents, and its currency.
public struct Amount: Sendable, Equatable {
    public var cents: Int64
    public var currency: String

    public init(cents: Int64, currency: String) {
        self.cents = cents
        self.currency = currency
    }
}

public struct Dose: Equatable, Sendable {
    public let time: String
    public let taken: Bool
}

private let quantity =
    "^\\d+(?:[.,]\\d+)?\\s*(?:(?:pacotes?|packs?|litros?|l|kg|g|un|unidades?|caixas?|boxes?|latas?|cans?|"
    + "garrafas?|bottles?|dúzias?|dozen)\\s+)?(?:de |of )?"

/// A line of a list without how much of it.
private func named(_ written: String) -> String {
    let text = written.trimmingCharacters(in: .whitespaces)
    let rest = text.replacingOccurrences(of: quantity, with: "", options: [.regularExpression, .caseInsensitive])
    return (rest.isEmpty ? text : rest).lowercased()
}

/// The ingredients of the meals of the week, each once, that the list of shopping neither holds nor had
/// marked. A meal without a day counts.
public func missingFor(_ meals: [Item], _ list: [Item], today: String, calendar: Calendar) -> [String] {
    let last = Days.adding(menuDays - 1, to: today, calendar)
    var had = Set(list.map { named($0.title) })
    return meals.filter { meal in meal.day.map { $0 >= today && $0 <= last } ?? true }
        .flatMap(\.ingredients)
        .map(named)
        .filter { !$0.isEmpty && had.insert($0).inserted }
        .map { $0.prefix(1).uppercased() + $0.dropFirst() }
}

/// One named as such, or else the one with most in it.
public func shoppingList(_ entries: [Item], _ words: any Words) -> String {
    var names: [String] = []
    for entry in entries where !names.contains(entry.list) { names.append(entry.list) }
    let count = { (name: String) in entries.filter { $0.list == name }.count }
    // The first of those with most, as on the other systems.
    let largest = names.reduce(nil as String?) { best, name in
        guard let best else { return name }
        return count(name) > count(best) ? name : best
    }
    return names.first { words.things_shopping.contains($0.lowercased()) } ?? largest ?? words.things_shoppingList
}

/// One line of a day: an event of a calendar, or a thing that has a date.
struct DayEntry: Equatable {
    let kind: String
    let title: String
    let place: String
    let day: String
    /// `HH:MM`; nothing for the whole day.
    let time: String?
}

private let inTheDay: Set = ["appointment", "reminder", "bill", "parcel"]

extension Agenda {
    /// What has a date from `today` on, the soonest first. Tasks are listed apart.
    func lines(from today: String, _ calendar: Calendar) -> [DayEntry] {
        let booked = events.map { event in
            let start = event.day ?? Days.text(at: event.startAt, calendar)
            // One that goes on for days is of today once it has begun.
            return DayEntry(
                kind: "event", title: event.title, place: event.place ?? "", day: max(start, today),
                time: event.day == nil ? Days.time(at: event.startAt, calendar) : nil)
        }
        let kept = items.filter { inTheDay.contains($0.kind) && $0.doneAt == nil }.compactMap { item in
            item.day.map {
                DayEntry(
                    kind: item.kind, title: item.title, place: item.field("where"), day: $0,
                    time: item.dueAt.map { Days.time(at: $0, calendar) })
            }
        }
        return (booked + kept).filter { $0.day >= today }
            .sorted { ($0.day, $0.time ?? "") < ($1.day, $1.time ?? "") }
    }
}
