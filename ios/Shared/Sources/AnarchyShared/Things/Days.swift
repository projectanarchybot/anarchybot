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

    /// The Monday of the week of `now`, so many weeks ahead.
    public static func monday(weeks: Int = 0, now: Date = Date(), _ calendar: Calendar = .current) -> String {
        // Sunday is 1 in the numbers of the system.
        let past = (Days.calendar(calendar).component(.weekday, from: now) + 5) % 7
        return adding(weeks * 7 - past, to: text(now, calendar), calendar)
    }
}
