// What one row says of a thing, whatever its kind: one function, so that there is one row
// (web/src/things/describe.ts), as on Android (Rows.kt).
import Foundation

private let soonDays = 30
private let weekDays = 7
private let letterTones = ["green", "blue", "pink", "violet", "orange"]

/// What a row begins with: a box to mark, the first letter of a name or the drawing of the kind.
public enum Lead: Sendable, Equatable {
    case check(Bool)
    case letter(String, tone: String)
    case drawn(Art, tone: String)
}

public struct RowView: Sendable, Equatable {
    public var lead: Lead?
    public var title: String
    public var sub = ""
    /// A word at the end of the line.
    public var end = ""
    public var tag: String?
    public var tagTone = ""
    /// A habit: how many times of those of the week.
    public var done: Int?
    public var of = 0
}

/// Who looks, to tell what is theirs from what others wrote.
public struct RowReader: Sendable {
    let words: any Words
    let pages: any PageWords
    let today: String
    let mine: Set<String>
    /// Who marked a thing and when, by its id.
    let marked: [String: (String, String)]
    let calendar: Calendar

    public init(
        words: any Words, pages: any PageWords, today: String, mine: Set<String>,
        marked: [String: (String, String)] = [:], calendar: Calendar = .current
    ) {
        self.words = words
        self.pages = pages
        self.today = today
        self.mine = mine
        self.marked = marked
        self.calendar = calendar
    }
}

/// "07:30" as a clock is read, "7:30".
public func clockSaid(_ time: String) -> String {
    clock(time)
}

/// The drawing of a kind, or a plain one for what has no screen of its own, such as a task.
public func lookOf(_ kind: String) -> (art: Art, tone: String) {
    thingKinds[kind].map { ($0.icon, $0.tone) } ?? (Icons.squareKanban, "field")
}

/// "Hoje", "Sexta, 25" within the week to come, "Domingo" within the one gone, "5 de janeiro" further.
public func dayLabel(
    _ w: any Words, _ pages: any PageWords, _ day: String, today: String, calendar: Calendar = .current
) -> String {
    guard let date = Days.date(day, calendar) else { return day }
    switch daysBetween(today, day, calendar) {
    case 0: return pages.things_today
    case 1: return pages.things_tomorrow
    case -1: return pages.things_yesterday
    case 2..<weekDays:
        return "\(w.weekday(date, calendar: calendar)), \(Days.calendar(calendar).component(.day, from: date))"
    case -(weekDays - 1)..<0: return w.weekday(date, calendar: calendar)
    default: return w.dayOfMonthSaid(date, calendar: calendar)
    }
}

extension Words {
    /// "5 de janeiro".
    public func dayOfMonthSaid(_ date: Date, calendar: Calendar = .current) -> String {
        formatted(date, language.hasPrefix("pt") ? "d 'de' MMMM" : "MMMM d", calendar)
    }

    /// The name of the month of a day, "março".
    public func monthName(_ date: Date, calendar: Calendar = .current) -> String {
        formatted(date, "LLLL", calendar)
    }

    private func formatted(_ date: Date, _ format: String, _ calendar: Calendar) -> String {
        let formatter = DateFormatter()
        formatter.locale = locale
        formatter.timeZone = calendar.timeZone
        formatter.dateFormat = format
        return formatter.string(from: date)
    }
}

private func daysToBirthday(_ birthday: String, today: String, _ calendar: Calendar) -> Int? {
    let year = Int(today.prefix(4)) ?? 0
    let monthDay = String(birthday.dropFirst(4))
    guard birthday.count == 10, Days.date(birthday, calendar) != nil else { return nil }
    let this = "\(year)\(monthDay)"
    return daysBetween(today, this >= today ? this : "\(year + 1)\(monthDay)", calendar)
}

extension Item {
    private func dayText(_ reader: RowReader) -> String {
        day.map { dayLabel(reader.words, reader.pages, $0, today: reader.today, calendar: reader.calendar) } ?? ""
    }

    private func since(_ reader: RowReader) -> String? {
        Days.date(field("used"), reader.calendar).map {
            reader.pages.things_unusedSince(reader.words.monthName($0, calendar: reader.calendar))
        }
    }

    public func row(_ reader: RowReader) -> RowView {
        let pages = reader.pages
        let drawn = Lead.drawn(lookOf(kind).art, tone: lookOf(kind).tone)
        switch kind {
        case "entry":
            let finished = doneAt != nil
            let by = madeBy ?? ""
            var added = text
            if !reader.mine.contains(by) {
                added = pages.things_added(by) + (text.isEmpty ? "" : ", \(text)")
            }
            var marked = ""
            if let one = reader.marked[id], !reader.mine.contains(one.0) {
                marked = "\(one.0), \(one.1.lowercased())"
            }
            return RowView(lead: .check(finished), title: title, sub: finished ? marked : added, end: field("quantity"))
        case "contact":
            let soon = daysToBirthday(field("birthday"), today: reader.today, reader.calendar)
            let birthday = soon.flatMap { $0 <= soonDays ? pages.things_birthdayIn($0) : nil }
            let tone = letterTones[Int(title.unicodeScalars.first?.value ?? 0) % letterTones.count]
            return RowView(
                lead: .letter(String(title.prefix(1)).uppercased(), tone: tone), title: title,
                sub: [field("how_known"), birthday ?? ""].filter { !$0.isEmpty }.joined(separator: ". "))
        case "parcel":
            let arrived = doneAt != nil
            let on = dayText(reader)
            let at = on.isEmpty ? "" : arrived ? pages.things_delivered(on) : pages.things_arrives(on)
            return RowView(
                lead: arrived ? .drawn(Icons.packageCheck, tone: "green") : drawn, title: title,
                sub: [at, field("last_state")].filter { !$0.isEmpty }.joined(separator: ". "),
                tag: arrived ? pages.things_arrived : pages.things_onTheWay, tagTone: arrived ? "green" : "blue")
        case "upkeep":
            var km = ""
            if case .number(let number)? = data["km"] { km = pages.things_atKm(Int(number)) }
            let on = dayText(reader)
            return RowView(
                lead: field("of") == "car" ? .drawn(Icons.car, tone: "orange") : drawn, title: title,
                sub: [km, on.isEmpty ? "" : pages.things_on(on)].filter { !$0.isEmpty }.joined(separator: ". "))
        case "habit":
            let monday = Days.adding(
                1 - Days.weekday(reader.today, reader.calendar), to: reader.today, reader.calendar)
            return RowView(lead: nil, title: title, done: doneSince(monday), of: timesAWeek)
        case "bookmark":
            let summary = field("summary")
            return RowView(lead: drawn, title: title, sub: summary.isEmpty ? field("address") : summary)
        case "meal":
            return RowView(lead: .drawn(Icons.utensils, tone: "pink"), title: title, sub: dayText(reader))
        case "expense", "bill", "subscription":
            return RowView(
                lead: drawn, title: title, sub: since(reader) ?? dayText(reader),
                end: amount.map { reader.words.price($0) } ?? "")
        default:
            let on = dayText(reader)
            return RowView(
                lead: drawn, title: title, sub: !on.isEmpty || thingKinds[kind] != nil ? on : pages.things_task)
        }
    }
}

/// The category a person or a bot wrote, in any language of the screen; any other word stays as it is.
public func categoryOf(_ written: String) -> String? {
    let said = written.trimmingCharacters(in: .whitespaces).lowercased()
    let languages: [any PageWords] = [pageWords(for: "pt"), pageWords(for: "en")]
    return categoryLooks.map(\.key).first { key in
        languages.contains { $0.things_categories[key]?.lowercased() == said }
    }
}
