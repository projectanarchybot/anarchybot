// The routines of today along a line, from early in the day to its end (web/src/routines/DayLine.svelte).
import Foundation

private let hour = 60
private let begins = 6 * hour
private let ends = 24 * hour
private let margin = 20.0
private let slot = 150.0
private let narrowest = 640.0

public struct Moment: Sendable, Equatable, Identifiable {
    public var id: String
    public var name: String
    public var agentId: String
    public var minutes: Int
    public var state: BotState
}

public struct Placed: Sendable, Equatable, Identifiable {
    public var moment: Moment
    public var x: Double
    public var above: Bool

    public var id: String { moment.id }
}

public struct DayOfRoutines: Sendable, Equatable {
    public var placed: [Placed]
    public var width: Double
    private var begins: Int

    init(placed: [Placed], width: Double, begins: Int) {
        self.placed = placed
        self.width = width
        self.begins = begins
    }

    /// Where a time of day falls, from the left.
    public func x(_ minutes: Int) -> Double {
        margin + Double(max(minutes, begins) - begins) / Double(ends - begins) * (width - margin)
    }
}

private func runs(_ at: When, on day: String, _ calendar: Calendar) -> Bool {
    if at.kind != "clock" { return false }
    guard let monthDay = at.monthDay else { return at.days.contains(Days.weekday(day, calendar)) }
    guard let date = Days.date(day, calendar),
        let month = Days.calendar(calendar).range(of: .day, in: .month, for: date)
    else { return false }
    // Past the end of the month means its last day.
    return Days.calendar(calendar).component(.day, from: date) == min(monthDay, month.count)
}

/// Those that are on and have an hour today, the earliest first.
public func todayOf(_ routines: [Routine], now: Date = Date(), calendar: Calendar = .current) -> [Moment] {
    let today = Days.text(now, calendar)
    return
        routines
        .filter { $0.on && runs($0.when, on: today, calendar) }
        .map { routine in
            let written = routine.when.at.split(separator: ":").map { Int($0) ?? 0 }
            let minutes = (written.first ?? 0) * hour + (written.count > 1 ? written[1] : 0)
            return Moment(
                id: routine.id, name: routine.name, agentId: routine.agentId, minutes: minutes,
                state: routineState(routine, now: now, calendar: calendar))
        }
        .sorted { $0.minutes < $1.minutes }
}

/// Sides are taken in turn going away from now, above first, so that neighbours do not meet; two that still
/// would on one side are pushed apart, and the line grows to hold them.
public func arrange(_ moments: [Moment], now: Int, room: Double) -> DayOfRoutines {
    let first = min(begins, moments.map { $0.minutes / hour * hour }.min() ?? begins)
    let width = max(room, narrowest, (Double(moments.count) / 2).rounded(.up) * slot)
    var day = DayOfRoutines(placed: [], width: width, begins: first)
    let past = moments.filter { $0.minutes <= now }.count
    var placed = moments.enumerated().map { at, one in
        let away = at < past ? past - 1 - at : at - past
        return Placed(moment: one, x: day.x(one.minutes), above: away % 2 == 0)
    }
    for above in [true, false] {
        let row = placed.indices.filter { placed[$0].above == above }
        var from = slot / 2
        for at in row {
            placed[at].x = max(placed[at].x, from)
            from = placed[at].x + slot
        }
        var to = width - slot / 2
        for at in row.reversed() {
            placed[at].x = min(placed[at].x, to)
            to = placed[at].x - slot
        }
    }
    day.placed = placed
    return day
}
