// Days as the things keep them, `YYYY-MM-DD`, which sorted as text are sorted as days.
import Foundation

public enum Days {
    /// Always the calendar of the wire, in the time zone of the person.
    public static func calendar(_ calendar: Calendar = .current) -> Calendar {
        var found = Calendar(identifier: .gregorian)
        found.timeZone = calendar.timeZone
        return found
    }

    public static func text(_ date: Date, _ calendar: Calendar = .current) -> String {
        let parts = Days.calendar(calendar).dateComponents([.year, .month, .day], from: date)
        return String(format: "%04d-%02d-%02d", parts.year ?? 0, parts.month ?? 0, parts.day ?? 0)
    }

    public static func text(at milliseconds: Int64, _ calendar: Calendar = .current) -> String {
        text(Date(timeIntervalSince1970: Double(milliseconds) / 1000), calendar)
    }

    /// The hour of a moment, `HH:MM`.
    public static func time(at milliseconds: Int64, _ calendar: Calendar = .current) -> String {
        let date = Date(timeIntervalSince1970: Double(milliseconds) / 1000)
        let parts = Days.calendar(calendar).dateComponents([.hour, .minute], from: date)
        return String(format: "%02d:%02d", parts.hour ?? 0, parts.minute ?? 0)
    }

    /// Monday is 1 and Sunday 7.
    public static func weekday(_ day: String, _ calendar: Calendar = .current) -> Int {
        guard let start = date(day, calendar) else { return 1 }
        // Sunday is 1 in the numbers of the system.
        return (Days.calendar(calendar).component(.weekday, from: start) + 5) % 7 + 1
    }

    /// Where the day begins.
    public static func date(_ day: String, _ calendar: Calendar = .current) -> Date? {
        let parts = day.split(separator: "-").compactMap { Int($0) }
        guard parts.count == 3 else { return nil }
        return Days.calendar(calendar).date(from: DateComponents(year: parts[0], month: parts[1], day: parts[2]))
    }

    /// The moment of an hour, `HH:MM`, of a day, in milliseconds.
    public static func moment(_ day: String, _ time: String, _ calendar: Calendar = .current) -> Int64? {
        let clock = time.split(separator: ":").compactMap { Int($0) }
        guard clock.count == 2, let start = date(day, calendar),
            let at = Days.calendar(calendar).date(bySettingHour: clock[0], minute: clock[1], second: 0, of: start)
        else { return nil }
        return Int64(at.timeIntervalSince1970 * 1000)
    }

    public static func adding(_ count: Int, to day: String, _ calendar: Calendar = .current) -> String {
        guard let start = date(day, calendar),
            let other = Days.calendar(calendar).date(byAdding: .day, value: count, to: start)
        else { return day }
        return text(other, calendar)
    }

    /// The first day of the month of `now`, so many months ahead.
    public static func firstOfMonth(months: Int = 0, now: Date = Date(), _ calendar: Calendar = .current) -> String {
        let first = String(text(now, calendar).prefix(8)) + "01"
        guard let start = date(first, calendar),
            let other = Days.calendar(calendar).date(byAdding: .month, value: months, to: start)
        else { return first }
        return text(other, calendar)
    }

    /// The days shown of the month that begins at `first`: whole weeks, from the Monday before it.
    public static func month(_ first: String, _ calendar: Calendar = .current) -> [String] {
        var days: [String] = []
        var monday = adding(1 - weekday(first, calendar), to: first, calendar)
        while days.isEmpty || monday.prefix(7) == first.prefix(7) {
            days += (0..<7).map { adding($0, to: monday, calendar) }
            monday = adding(7, to: monday, calendar)
        }
        return days
    }

    /// The Monday of the week of `now`, so many weeks ahead.
    public static func monday(weeks: Int = 0, now: Date = Date(), _ calendar: Calendar = .current) -> String {
        let today = text(now, calendar)
        return adding(weeks * 7 - (weekday(today, calendar) - 1), to: today, calendar)
    }
}
