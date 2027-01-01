// What the page of health counts from the things: the doses of today and a measure over a week
// (web/src/things/health.ts).
import Foundation

private let weekDays = 7

extension Item {
    /// The number a reading measured.
    public var value: Double? {
        switch data["value"] {
        case .number(let number)?: Double(number)
        case .decimal(let decimal)?: decimal
        default: nil
        }
    }

    /// Whether today is still within the days a medicine is taken.
    public func takenOn(_ today: String) -> Bool {
        field("until").isEmpty || field("until") >= today
    }
}

/// A value as it is written: 72, 71.5.
public func written(_ value: Double) -> String {
    value == value.rounded() && abs(value) < 1e15 ? String(Int64(value)) : String(value)
}

public struct MeasuredDay: Sendable, Equatable, Identifiable {
    public var day: String
    public var reading: Item?

    public var id: String { day }
}

public struct MeasuredWeek: Sendable, Equatable {
    /// What is measured.
    public var measure: String
    public var days: [MeasuredDay]
    public var lowest: Double
    public var highest: Double
    public var last: Item

    /// How high a day is drawn, from 0 for the lowest of the week to 1 for the highest.
    public func height(of reading: Item) -> Double {
        let span = highest - lowest
        return ((reading.value ?? lowest) - lowest) / (span == 0 ? 1 : span)
    }
}

/// The readings of one measure over the last seven days, the latest of each day; none without one.
public func weekOf(_ health: [Item], today: String, calendar: Calendar = .current) -> MeasuredWeek? {
    let measured =
        health
        .filter { $0.value != nil && !$0.field("measure").isEmpty && $0.day != nil }
        .sorted { ($0.day ?? "", $0.createdAt) < ($1.day ?? "", $1.createdAt) }
    guard let last = measured.last else { return nil }
    let measure = last.field("measure")
    let days = (0..<weekDays).reversed().map { back in
        let day = Days.adding(-back, to: today, calendar)
        return MeasuredDay(day: day, reading: measured.last { $0.day == day && $0.field("measure") == measure })
    }
    let values = days.compactMap { $0.reading?.value }
    guard let lowest = values.min(), let highest = values.max() else { return nil }
    return MeasuredWeek(measure: measure, days: days, lowest: lowest, highest: highest, last: last)
}
