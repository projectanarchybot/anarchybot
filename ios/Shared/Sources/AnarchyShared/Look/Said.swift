// What the app says of times and of the steps of a bot, in the words of the web.
import Foundation

/// The one of the languages of the app that speaks to who has `language`, as the system names it ("pt-BR").
public func tongue(of language: String) -> String { language.hasPrefix("pt") ? "pt" : "en" }

public func words(for language: String) -> any Words {
    tongue(of: language) == "pt" ? PtWords() : EnWords()
}

/// The words of what opens after the first screen.
public func pageWords(for language: String) -> any PageWords {
    tongue(of: language) == "pt" ? PtPageWords() : EnPageWords()
}

extension Words {
    public func stepName(_ kind: String, form: Int = 0) -> String {
        step[kind].flatMap { $0.indices.contains(form) ? $0[form] : nil } ?? kind
    }

    public func doing(_ kind: String, _ target: String) -> String {
        "\(stepName(kind)) \(target)".trimmingCharacters(in: .whitespaces)
    }

    public func doing(_ now: Doing) -> String {
        doing(now.kind, now.target)
    }

    public func request(_ kind: String) -> String {
        kind == "press" ? mayISend : requestNames[kind] ?? kind
    }

    /// When something comes, in a list: only its time today, with its day otherwise.
    public func comingIn(_ at: Int64, locale: Locale, now: Date = Date(), calendar: Calendar = .current) -> String {
        let date = Date(timeIntervalSince1970: Double(at) / 1000)
        let time = clock(at, locale: locale, calendar: calendar)
        if calendar.isDate(date, inSameDayAs: now) { return time }
        let formatter = DateFormatter()
        formatter.locale = locale
        formatter.timeZone = calendar.timeZone
        formatter.dateStyle = .short
        return onDay("\(formatter.string(from: date)), \(time)")
    }

    /// The hour for today, "ontem" for the day before and the date for the rest.
    public func when(_ at: Int64, locale: Locale, now: Date = Date(), calendar: Calendar = .current) -> String {
        if at <= 0 { return "" }
        let date = Date(timeIntervalSince1970: Double(at) / 1000)
        let formatter = DateFormatter()
        formatter.locale = locale
        formatter.timeZone = calendar.timeZone
        if calendar.isDate(date, inSameDayAs: now) {
            formatter.timeStyle = .short
        } else if let before = calendar.date(byAdding: .day, value: -1, to: now),
            calendar.isDate(date, inSameDayAs: before)
        {
            return yesterday
        } else {
            formatter.dateStyle = .short
        }
        return formatter.string(from: date)
    }
}

extension Words {
    func capitalized(_ text: String) -> String {
        String(text.prefix(1)).uppercased(with: Locale(identifier: language)) + String(text.dropFirst())
    }

    private func written(_ date: Date, _ template: String, _ calendar: Calendar) -> String {
        let formatter = DateFormatter()
        formatter.locale = Locale(identifier: language)
        formatter.timeZone = calendar.timeZone
        formatter.setLocalizedDateFormatFromTemplate(template)
        return formatter.string(from: date)
    }

    /// "Quinta": a day of the week by its name.
    public func weekday(_ date: Date, calendar: Calendar = .current) -> String {
        capitalized(written(date, "EEEE", calendar).replacingOccurrences(of: "-feira", with: ""))
    }

    /// "Dezembro", with the year when it is not this one.
    public func monthTitle(_ date: Date, now: Date = Date(), calendar: Calendar = .current) -> String {
        let name = capitalized(written(date, "LLLL", calendar))
        let year = Days.calendar(calendar).component(.year, from: date)
        return year == Days.calendar(calendar).component(.year, from: now) ? name : "\(name) \(year)"
    }

    /// The first letter of a day of the week, for the seven days of a week.
    public func dayLetter(_ date: Date, calendar: Calendar = .current) -> String {
        String(weekday(date, calendar: calendar).prefix(1))
    }

    /// "Sexta-feira, 1 de janeiro": a day with the month written out.
    public func longDate(_ date: Date, calendar: Calendar = .current) -> String {
        longDay(Days.text(date, calendar), calendar)
    }

    /// A day and its month, as short as the language writes them.
    public func shortDay(_ date: Date, calendar: Calendar = .current) -> String {
        written(date, "dMMM", calendar)
    }

    /// The day something is for, `YYYY-MM-DD`: "Hoje", "Quinta" or a date (dayFor of web/src/board).
    public func dayFor(_ day: String, now: Date = Date(), calendar: Calendar = .current) -> String {
        guard let date = Days.date(day, calendar) else { return day }
        switch daysBetween(Days.text(now, calendar), day, calendar) {
        case 0: return capitalized(today)
        case 1: return capitalized(tomorrow)
        case 2...6: return weekday(date, calendar: calendar)
        default: return shortDay(date, calendar: calendar)
        }
    }

    /// "Hoje", "Amanhã" or "Quinta, 24", over the things of a day of the agenda.
    public func dayHeading(_ day: String, now: Date = Date(), calendar: Calendar = .current) -> String {
        guard let date = Days.date(day, calendar) else { return day }
        switch daysBetween(Days.text(now, calendar), day, calendar) {
        case 0: return agendaPage_today
        case 1: return agendaPage_tomorrow
        default: return "\(weekday(date, calendar: calendar)), \(Days.calendar(calendar).component(.day, from: date))"
        }
    }

    /// Since when something is: the hour today, "ontem, 14:00", or the day and its month.
    public func since(_ at: Int64, now: Date = Date(), calendar: Calendar = .current) -> String {
        let date = Date(timeIntervalSince1970: Double(at) / 1000)
        let time = clock(at, locale: Locale(identifier: language), calendar: calendar)
        if calendar.isDate(date, inSameDayAs: now) { return time }
        if let before = calendar.date(byAdding: .day, value: -1, to: now), calendar.isDate(date, inSameDayAs: before) {
            return app_account_yesterdayAt(time)
        }
        return written(date, "dMMMM", calendar)
    }

    /// When something was finished this week: the hour today, the day of the week before.
    public func finishedAt(_ at: Int64, now: Date = Date(), calendar: Calendar = .current) -> String {
        let date = Date(timeIntervalSince1970: Double(at) / 1000)
        if calendar.isDate(date, inSameDayAs: now) {
            return clock(at, locale: Locale(identifier: language), calendar: calendar)
        }
        return weekday(date, calendar: calendar)
    }
}

/// How many days from one day to another.
public func daysBetween(_ first: String, _ last: String, _ calendar: Calendar = .current) -> Int {
    guard let from = Days.date(first, calendar), let to = Days.date(last, calendar) else { return 0 }
    return Days.calendar(calendar).dateComponents([.day], from: from, to: to).day ?? 0
}

/// An hour of the day, as the system writes it.
public func clock(_ at: Int64, locale: Locale, calendar: Calendar = .current) -> String {
    let formatter = DateFormatter()
    formatter.locale = locale
    formatter.timeZone = calendar.timeZone
    formatter.timeStyle = .short
    return formatter.string(from: Date(timeIntervalSince1970: Double(at) / 1000))
}

/// A running time, "2:14" or "1:02:14".
public func stopwatch(_ ms: Int64) -> String {
    let total = max(0, ms / 1000)
    let (hours, minutes, seconds) = (total / 3600, total / 60 % 60, total % 60)
    let two = { (value: Int64) in value < 10 ? "0\(value)" : "\(value)" }
    return hours > 0 ? "\(hours):\(two(minutes)):\(two(seconds))" : "\(minutes):\(two(seconds))"
}

/// How long a step took, as the web writes it.
public func took(_ ms: Int64, locale: Locale) -> String {
    let total = Int((Double(ms) / 1000).rounded())
    if ms < 10_000 { return String(format: "%.1f s", locale: locale, Double(ms) / 1000) }
    if total < 60 { return "\(total) s" }
    if total % 60 == 0 { return "\(total / 60) min" }
    return "\(total / 60) min \(total % 60) s"
}
