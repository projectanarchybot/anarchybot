// What was written here and the server has not shown yet, put over what was read of it.
import Foundation

/// Something the person wrote. Taken by the server, it stays until what is read says it too.
public struct Write: Sendable, Equatable {
    public var command: Command
    public var taken = false
}

private let hour: Int64 = 3_600_000

/// `YYYY-MM-DD` or `YYYY-MM-DDTHH:MM`: its day, and its moment when it has an hour.
private func moment(_ date: String, _ calendar: Calendar) -> (day: String?, at: Int64?) {
    if date.isEmpty { return (nil, nil) }
    let parts = date.split(separator: "T", maxSplits: 1).map(String.init)
    let day = parts[0]
    let at = parts.count > 1 ? Days.moment(day, parts[1], calendar) : nil
    return (day, at)
}

extension [Item] {
    /// The things of a page with what was written over them. `bots` turns a name into who it is.
    public func after(_ writes: [Write], bots: [Agent], calendar: Calendar = .current, now: Date = Date()) -> [Item] {
        writes.reduce(self) { items, write in
            let fields = write.command.fields
            let id = fields["id"]?.string
            switch write.command.type {
            case "saveItem": return items.saved(fields["item"]?.fields ?? [:], bots, calendar)
            case "moveItem": return items.moved(id, to: fields["stage"]?.string, before: fields["before"]?.string)
            case "startItem": return items.moved(id, to: "doing", before: nil)
            case "removeItem": return items.filter { $0.id != id }
            case "finishItem":
                return items.finished(
                    id, done: fields["done"]?.isYes == true, at: fields["at"]?.string, calendar: calendar, now: now)
            default: return items
            }
        }
    }

    private func saved(_ input: [String: Value], _ bots: [Agent], _ calendar: Calendar) -> [Item] {
        guard let id = input["id"]?.string else { return self }
        let before = first { $0.id == id }
        guard let kind = input["kind"]?.string ?? before?.kind else { return self }
        var after = before ?? Item(id: id, kind: kind, stage: kind == "task" ? "todo" : nil)
        after.kind = kind
        after.list = input["list"]?.string ?? after.list
        after.title = input["title"]?.string ?? after.title
        after.text = input["text"]?.string ?? after.text
        if case .object(let written) = input["data"] {
            let kept = after.data.fields.merging(written) { _, ours in ours }
            after.data = .object(kept.filter { $0.value != .nothing })
        }
        if let date = input["date"]?.string {
            let at = moment(date, calendar)
            after.day = at.day
            after.dueAt = at.at
        }
        if let agent = input["agent"]?.string { after.agentId = bots.first { $0.name == agent }?.id }
        return before == nil ? self + [after] : map { $0.id == id ? after : $0 }
    }

    /// Marked or unmarked: a habit by the day, a medicine by the dose, the rest once and for all.
    private func finished(_ id: String?, done: Bool, at: String?, calendar: Calendar, now: Date) -> [Item] {
        map { item in
            guard item.id == id else { return item }
            var item = item
            if item.kind == "habit" || at != nil {
                let mark = [Days.text(now, calendar), at].compactMap(\.self).joined(separator: " ")
                var marks = (item.data["marks"]?.items ?? []).filter { $0 != .text(mark) }
                if done { marks.append(.text(mark)) }
                item.data = .object(item.data.fields.merging(["marks": .list(marks)]) { _, ours in ours })
            } else {
                item.doneAt = done ? Int64(now.timeIntervalSince1970 * 1000) : nil
                if item.stage != nil { item.stage = done ? "done" : "todo" }
            }
            return item
        }
    }

    /// A card goes to the stage, ahead of `before` or after the others.
    private func moved(_ id: String?, to stage: String?, before: String?) -> [Item] {
        guard var card = first(where: { $0.id == id }), let stage else { return self }
        card.stage = stage
        if stage != "done" { card.doneAt = nil }
        var others = filter { $0.id != card.id }
        others.insert(card, at: others.firstIndex { $0.id == before } ?? others.endIndex)
        return others
    }
}

extension Agenda {
    /// The days of the agenda, with what was written over them.
    public func after(_ writes: [Write], bots: [Agent], calendar: Calendar = .current) -> Agenda {
        var events = events
        for write in writes where write.command.type == "putEvent" {
            events = put(events, write.command.fields["event"]?.fields ?? [:], write.command.key ?? "", calendar)
        }
        return Agenda(items: items.after(writes, bots: bots, calendar: calendar), events: events)
    }

    private func put(
        _ events: [CalendarEvent], _ input: [String: Value], _ name: String, _ calendar: Calendar
    ) -> [CalendarEvent] {
        let id = input["id"]?.string
        if input["remove"]?.isYes == true { return events.filter { $0.id != id } }
        let before = events.first { $0.id == id }
        var after = before ?? CalendarEvent(id: name, calendar: input["calendar"]?.string ?? "")
        after.title = input["title"]?.string ?? after.title
        after.place = input["place"]?.string ?? after.place
        after.notes = input["notes"]?.string ?? after.notes
        if let start = input["start"]?.string.map({ moment($0, calendar) }) {
            let end = input["end"]?.string.map { moment($0, calendar) }
            after.day = start.at == nil ? start.day : nil
            after.until = start.at == nil ? end?.day ?? start.day : nil
            after.startAt = start.at ?? after.startAt
            after.endAt = end?.at ?? after.startAt + hour
        }
        return before == nil ? events + [after] : events.map { $0.id == id ? after : $0 }
    }
}
