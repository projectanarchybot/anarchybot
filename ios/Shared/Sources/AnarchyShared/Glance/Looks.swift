// The news the widgets get: what was pressed is taken to the server and what they show is read again. As
// Android's (Looks.kt), over a session that is open only meanwhile.
import Foundation

private let patience = Duration.seconds(8)
private let dayMs: Int64 = 24 * 60 * 60 * 1000
private let agendaDays = 7
/// When a bill put off is told of again.
private let laterAt = "T09:00"

/// An answer that comes once: from the server, or from nobody in time.
@TeamActor
private final class Once {
    private var waiting: CheckedContinuation<Reply?, Never>?

    init(_ waiting: CheckedContinuation<Reply?, Never>) {
        self.waiting = waiting
    }

    func take(_ reply: Reply?) {
        waiting?.resume(returning: reply)
        waiting = nil
    }
}

/// The id of a thing made by a press comes out of the press, so that sending it again makes nothing new.
func madeId(_ seed: String) -> String {
    var halves = ""
    for start in [UInt64(0xcbf2_9ce4_8422_2325), 0x8422_2325_cbf2_9ce4] {
        let hash = seed.utf8.reduce(start) { ($0 ^ UInt64($1)) &* 0x0000_0100_0000_01b3 }
        let text = String(hash, radix: 16)
        halves += String(repeating: "0", count: 16 - text.count) + text
    }
    return halves
}

@TeamActor
public struct Looks {
    private let session: Session
    private let shelf: Shelf
    private let calendar: Calendar

    public init(session: Session, shelf: Shelf, calendar: Calendar = .current) {
        self.session = session
        self.shelf = shelf
        self.calendar = calendar
    }

    /// Takes what was pressed and reads again what `shown` reads. False when the server was not reached; an
    /// entry that ended empties every widget.
    public func now(_ shown: Set<Glance>) async -> Bool {
        session.start()
        defer { session.stop() }
        guard await reached() else { return false }
        let me = session.state.me
        let server = session.server.key
        let pressed = shelf.pending
        let made = Int64(Date().timeIntervalSince1970 * 1000)
        // What is of another server or person, or too old to still be meant, is let go.
        var settled = pressed.filter { $0.server != server || $0.person != me || made - $0.made > dayMs }
        for one in pressed where !settled.contains(one) {
            if await deliver(one) { settled.append(one) }
        }
        let fetched = await read(shown, me)
        if let fetched { shelf.keep(shelf.fetched.refreshed(with: fetched)) }
        // Let go only now, so that what was pressed does not flicker back.
        if fetched != nil { shelf.settle(settled) }
        if let workspace = session.state.workspace, let language = shelf.snapshot?.language {
            shelf.keep(Snapshot(server: server, workspace: workspace, language: language))
        }
        return fetched != nil
    }

    /// Stops what a bot is doing in a conversation. False when the server did not say it took it.
    public func halt(_ conversationId: String, agentId: String) async -> Bool {
        session.start()
        defer { session.stop() }
        guard await reached() else { return false }
        return await ask(Commands.stop(conversationId, agentId: agentId)) != nil
    }

    /// Waits for the server and for the team, which comes right after the welcome.
    private func reached() async -> Bool {
        let waited = ContinuousClock.now + patience
        while session.state.link != .online {
            if session.state.link == .signedOut {
                shelf.forget()
                return false
            }
            guard ContinuousClock.now < waited, (try? await Task.sleep(for: .milliseconds(100))) != nil else {
                return false
            }
        }
        while session.state.workspace?.me == nil, ContinuousClock.now < waited {
            guard (try? await Task.sleep(for: .milliseconds(100))) != nil else { return false }
        }
        return true
    }

    private func ask(_ command: Command) async -> Reply? {
        await withCheckedContinuation { waiting in
            let once = Once(waiting)
            session.tell(command) { once.take($0) }
            Task {
                try? await Task.sleep(for: patience)
                once.take(nil)
            }
        }
    }

    /// True once the server has said yes or no: the widget then shows what the server holds.
    private func deliver(_ pending: Pending) async -> Bool {
        let act = pending.act
        let tomorrow = Days.adding(1, to: Days.text(at: pending.made, calendar), calendar)
        let commands: [Command]
        switch act.deed {
        case .done: commands = [.finishItem(act.target, done: true, at: act.at)]
        case .undone: commands = [.finishItem(act.target, done: false, at: act.at)]
        case .later:
            commands = [
                .saveItem([
                    "id": .text(act.target), "version": .number(Int64(act.version)),
                    "remind": .text(tomorrow + laterAt),
                ])
            ]
        case .add:
            commands = act.title.split(separator: "\n").map { line in
                .saveItem([
                    "id": .text(madeId("\(pending.server) \(act.key) \(line) \(pending.made)")),
                    "kind": .text(act.kind), "list": .text(act.list), "title": .text(String(line)),
                    "version": .number(0),
                ])
            }
        case .yes: commands = [Commands.answer(act.target, "once")]
        }
        // A task or a bill that comes back moves on each time it is finished: only as it was when pressed.
        if act.deed == .done, act.kind == "task" || act.kind == "bill" {
            guard let current = await items(act.kind, done: false) else { return false }
            if !current.contains(where: { $0.id == act.target && $0.version == act.version }) { return true }
        }
        for command in commands {
            guard await ask(command) != nil else { return false }
        }
        return true
    }

    private func items(_ kind: String, done: Bool? = nil, doneSince: Int64? = nil) async -> [Item]? {
        await ask(.items(page: 0, done: done, doneSince: doneSince, kind: kind))?.read([Item].self, at: "items")
    }

    /// Everything the widgets read. Nothing when any of it did not come.
    private func read(_ shown: Set<Glance>, _ me: String) async -> Fetched? {
        let moment = Int64(Date().timeIntervalSince1970 * 1000)
        let today = Days.text(at: moment, calendar)
        var fetched = Fetched(server: session.server.key, person: me, at: moment)
        for kind in Set(shown.flatMap(\.reads)).sorted() {
            switch kind {
            // Marked ones of the list of shopping stay on it.
            case "entry":
                guard let all = await items(kind) else { return nil }
                fetched.items[kind] = all
            case "task":
                let monday = Days.adding(1 - Days.weekday(today, calendar), to: today, calendar)
                let since = Days.moment(monday, "00:00", calendar)
                guard let open = await items(kind, done: false),
                    let done = await items(kind, done: true, doneSince: since)
                else { return nil }
                fetched.items[kind] = open + done
            default:
                guard let open = await items(kind, done: false) else { return nil }
                fetched.items[kind] = open
            }
        }
        if shown.contains(.money) {
            let month = String(today.prefix(7))
            guard let page = await ask(.money(month: month))?.read(MoneyPage.self, at: "money") else { return nil }
            // The first, as on the page; a month with nothing spent has none.
            var spent = page.months.first ?? Spent()
            spent.month = month
            fetched.spent = spent
        }
        if shown.contains(.week) {
            guard let home = await ask(Commands.home())?.read(Home.self, at: "home") else { return nil }
            fetched.week = home.week
        }
        if shown.contains(.morning) {
            guard let listed = await ask(.routines())?.read(Routines.self, at: "routines") else { return nil }
            fetched.routines = listed.list
        }
        if shown.contains(where: \.readsAgenda) {
            let until = Days.adding(agendaDays, to: today, calendar)
            guard let agenda = await ask(.agenda(from: today, to: until))?.read(Agenda.self, at: "agenda") else {
                return nil
            }
            fetched.agenda = agenda
        }
        return fetched
    }
}

private struct MoneyPage: Codable {
    @Lenient var months: [Spent]
}

private struct Routines: Codable {
    @Lenient var list: [Routine]
}
