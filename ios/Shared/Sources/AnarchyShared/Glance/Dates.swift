// Dates, hours and money as the person reads them on a widget.
import Foundation

private let week = 7

/// `7:30`, as a clock is read.
func clock(_ time: String) -> String {
    time.hasPrefix("0") ? String(time.dropFirst()) : time
}

extension Words {
    public var locale: Locale { Locale(identifier: language) }

    private func written(_ day: String, _ portuguese: String, _ english: String, _ calendar: Calendar) -> String {
        guard let date = Days.date(day, calendar) else { return day }
        let format = DateFormatter()
        format.calendar = Days.calendar(calendar)
        format.timeZone = format.calendar.timeZone
        format.locale = locale
        format.dateFormat = language.hasPrefix("pt") ? portuguese : english
        return format.string(from: date).replacingOccurrences(of: "-feira", with: "")
    }

    public func sentence(_ text: String) -> String {
        text.prefix(1).uppercased(with: locale) + text.dropFirst()
    }

    /// `Quarta, 23 de dezembro`.
    func longDay(_ day: String, _ calendar: Calendar) -> String {
        sentence(written(day, "EEEE, d 'de' MMMM", "EEEE, d MMMM", calendar))
    }

    /// A day near enough goes by its name.
    func shortDay(_ day: String, today: String, _ calendar: Calendar) -> String {
        if day >= today, day < Days.adding(week, to: today, calendar) {
            written(day, "EEEE", "EEEE", calendar).lowercased(with: locale)
        } else {
            written(day, "d 'de' MMM", "d MMM", calendar)
        }
    }

    /// Without its cents when there are none, as `R$ 1.240`.
    public func money(_ amount: Amount) -> String {
        written(amount, cents: amount.cents % 100 == 0 ? 0 : 2)
    }

    /// With its cents, as the pages write it.
    public func price(_ amount: Amount) -> String {
        written(amount, cents: 2)
    }

    private func written(_ amount: Amount, cents: Int) -> String {
        guard !amount.currency.isEmpty else { return "" }
        let value = Decimal(amount.cents) / 100
        let style = Decimal.FormatStyle.Currency(code: amount.currency, locale: locale)
            .precision(.fractionLength(cents))
        return value.formatted(style).replacingOccurrences(of: "\u{00A0}", with: " ")
    }
}

/// The currency meant by an amount that says none, by the language of the screen.
public func homeCurrency(_ language: String) -> String { language.hasPrefix("pt") ? "BRL" : "USD" }
