// What the app says of times and of the steps of a bot, in the words of the web.
import Foundation

public func words(for language: String) -> any Words {
    language.hasPrefix("pt") ? PtWords() : EnWords()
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
        let formatter = DateFormatter()
        formatter.locale = locale
        formatter.timeZone = calendar.timeZone
        formatter.timeStyle = .short
        let time = formatter.string(from: date)
        if calendar.isDate(date, inSameDayAs: now) { return time }
        formatter.timeStyle = .none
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

/// How long a step took, as the web writes it.
public func took(_ ms: Int64, locale: Locale) -> String {
    let total = Int((Double(ms) / 1000).rounded())
    if ms < 10_000 { return String(format: "%.1f s", locale: locale, Double(ms) / 1000) }
    if total < 60 { return "\(total) s" }
    if total % 60 == 0 { return "\(total / 60) min" }
    return "\(total / 60) min \(total % 60) s"
}
