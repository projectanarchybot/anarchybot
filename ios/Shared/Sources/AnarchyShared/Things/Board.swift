// The rules of the board (web/src/board): which cards a bot is on, the line of those that wait for one another
// and since when what was done is shown.
import Foundation

extension Item {
    /// A bot is on it: taking it out of there stops the bot.
    public var withBot: Bool { stage == "doing" || stage == "waiting" }
}

/// What was done before this Monday leaves the board.
public func startOfWeek(now: Date = Date(), calendar: Calendar = .current) -> Int64 {
    let monday = Days.date(Days.monday(now: now, calendar), calendar) ?? now
    return Int64(monday.timeIntervalSince1970 * 1000)
}

extension TeamState {
    /// The cards that wait for one another, the next first, with what was just asked of it.
    public var line: [String] {
        let asked = writes.last { $0.command.type == "lineUp" }?.command.fields["ids"]
        return asked?.items.compactMap(\.string) ?? answer(Questions.line) ?? []
    }
}
