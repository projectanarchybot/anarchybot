// What the profile makes of the requests of each day of a year, as web/src/settings/sections/year.ts.
import Foundation

private var utc: Calendar {
    var calendar = Calendar(identifier: .gregorian)
    calendar.timeZone = TimeZone(identifier: "UTC") ?? calendar.timeZone
    return calendar
}

/// The day of the week of the first of January, Sunday as 0.
private func firstWeekday(_ year: Int) -> Int {
    let first = utc.date(from: DateComponents(year: year, month: 1, day: 1)) ?? Date(timeIntervalSince1970: 0)
    return utc.component(.weekday, from: first) - 1
}

/// How many requests fell on each weekday, Sunday first.
public func byWeekday(year: Int, days: [Int]) -> [Int] {
    let first = firstWeekday(year)
    var sums = [Int](repeating: 0, count: 7)
    for (day, requests) in days.enumerated() { sums[(first + day) % 7] += requests }
    return sums
}

/// One column for each week, Sunday on top: how much each day had, from 0 (none) to 3 (much), and nothing for
/// the days of the first week that are of the year before.
public func yearColumns(year: Int, days: [Int]) -> [[Int?]] {
    let most = max(1, days.max() ?? 0)
    let cells: [Int?] =
        Array(repeating: nil, count: firstWeekday(year))
        + days.map { $0 == 0 ? 0 : Int((Double($0) / Double(most) * 3).rounded(.up)) }
    return stride(from: 0, to: cells.count, by: 7).map { Array(cells[$0..<min($0 + 7, cells.count)]) }
}

public struct YearShare: Sendable, Equatable {
    public var bot: YearBot
    /// Of a hundred.
    public var share: Int
}

/// The share of each bot, the largest first: of what it cost, or of the requests where no cost is known.
public func shares(_ bots: [YearBot]) -> [YearShare] {
    let spent = bots.reduce(0) { $0 + $1.spentUsd }
    let asked = bots.reduce(0) { $0 + $1.requests }
    return bots.map { bot in
        let part = spent > 0 ? bot.spentUsd / spent : asked > 0 ? Double(bot.requests) / Double(asked) : 0
        return YearShare(bot: bot, share: Int((part * 100).rounded()))
    }
    .sorted { $0.share > $1.share }
}
