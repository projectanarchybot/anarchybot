// What is known when a widget is drawn: the team, what was read for it and what was pressed and has not
// got there yet.
import Foundation

/// After this long without news, what is shown says since when.
public let oldAfterMs: Int64 = 2 * 60 * 60 * 1000

public struct Input {
    let words: any Words
    /// Nothing while the device is not in a server.
    let team: TeamState?
    let choice: Picked?
    let server: String
    let now: Int64
    let calendar: Calendar
    private let fetched: Fetched
    private let acts: [Act]

    public init(
        words: any Words, team: TeamState?, choice: Picked?, server: String, fetched: Fetched, pending: [Pending],
        now: Int64, calendar: Calendar = .current
    ) {
        self.words = words
        self.team = team
        self.choice = choice
        self.server = server
        self.now = now
        self.calendar = calendar
        let mine = team != nil && fetched.server == server && fetched.person == team?.me
        self.fetched = mine ? fetched : Fetched()
        acts = pending.filter { $0.server == server && $0.person == team?.me }.map(\.act)
    }

    var today: String { Days.text(at: now, calendar) }

    var time: String { Days.time(at: now, calendar) }

    /// The choice, when it was made in this server by this person.
    var chosen: Picked? { choice.flatMap { team != nil && $0.server == server && $0.person == team?.me ? $0 : nil } }

    var agenda: Agenda { fetched.agenda }

    var routines: [Routine]? { fetched.routines }

    var heard: [Piece] { fetched.heard }

    /// Who one talks to when no bot was chosen for the widget.
    var mainBot: String? { team?.assistantId ?? team?.bots.first?.id }

    /// Of this month only: the total of another is not of now.
    var spent: Spent? { fetched.spent.flatMap { $0.month == String(today.prefix(7)) ? $0 : nil } }

    /// Of this week only.
    var week: [WeekNumber]? {
        fetched.week.flatMap { monday(of: day(of: fetched.at)) == monday(of: today) ? $0 : nil }
    }

    func day(of at: Int64) -> String { Days.text(at: at, calendar) }

    func monday(of day: String) -> String { Days.adding(1 - Days.weekday(day, calendar), to: day, calendar) }

    var since: String? {
        fetched.at > 0 && now - fetched.at > oldAfterMs
            ? words.app_oldSince(clock(Days.time(at: fetched.at, calendar))) : nil
    }

    func asked(_ approvalId: String) -> Bool { acts.contains { $0.deed == .yes && $0.target == approvalId } }

    /// The lines pressed to be put on a list, as things of it until the server has them.
    func added(to list: String) -> [Item] {
        var seen: Set<String> = []
        return acts.filter { $0.deed == .add && $0.list == list && seen.insert($0.key).inserted }.flatMap { act in
            act.title.split(separator: "\n").map {
                Item(id: "\(act.key):\($0)", kind: act.kind, list: list, title: String($0))
            }
        }
    }

    func put(off item: Item) -> Bool { acts.contains { $0.deed == .later && $0.target == item.id } }

    /// The things of a kind, as they will be once what was pressed gets there.
    func things(_ kind: String) -> [Item] { (fetched.items[kind] ?? []).map(after) }

    private func after(_ item: Item) -> Item {
        acts.filter { $0.target == item.id }.reduce(item) { held, act in
            var next = held
            switch act.deed {
            case .done where held.kind == "habit" || held.kind == "medicine":
                var fields = held.data.fields
                let mark = act.at.map { "\(today) \($0)" } ?? today
                fields["marks"] = .list((held.data["marks"]?.items ?? []) + [.text(mark)])
                next.data = .object(fields)
            case .done: next.doneAt = now
            case .undone: next.doneAt = nil
            default: break
            }
            return next
        }
    }

    func bot(_ id: String) -> Face {
        let agent = team?.agent(id)
        return Face(
            shape: agent?.shape ?? "", color: agent?.color ?? "",
            state: team?.stateOf(id, now: now) ?? .resting)
    }
}
