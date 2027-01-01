// What the screens make of a meeting and of the calls of a conversation, as web/src/lib/thread.ts and
// web/src/meetings do.
import Foundation

extension Meeting {
    /// The minutes of the agenda that are still to come.
    public var minutesLeft: Int { topics.filter { $0.state != "done" }.reduce(0) { $0 + $1.minutes } }

    /// What the person may change of it, as it stands.
    public var edit: MeetingEdit {
        MeetingEdit(
            bots: bots.map(\.agentId),
            topics: topics.map { TopicEdit(id: $0.id, title: $0.title, agentId: $0.agentId, minutes: $0.minutes) },
            toBoard: toBoard, every: every, weekday: weekday, at: at, turnLimit: turnLimit)
    }
}

extension Words {
    /// Where a meeting stands: "Estoque, 2 de 4", or its title between topics.
    public func place(of meeting: Meeting) -> String {
        guard let at = meeting.topics.firstIndex(where: { $0.state == "now" }) else { return meeting.title }
        return meetings_place(meeting.topics[at].title, at + 1, meeting.topics.count)
    }

    /// A day due, as said after a name: "hoje", "quarta-feira", or the date when far. `day` is `YYYY-MM-DD`.
    public func dueDay(_ day: String, now: Date = Date(), calendar: Calendar = .current) -> String {
        guard let date = Days.date(day, calendar) else { return day }
        let formatter = DateFormatter()
        formatter.locale = Locale(identifier: language)
        formatter.timeZone = calendar.timeZone
        switch daysBetween(Days.text(now, calendar), day, calendar) {
        case 0: return today
        case 1: return tomorrow
        case -1: return yesterday
        case 2...6: formatter.dateFormat = "EEEE"
        default: formatter.dateFormat = "d MMM"
        }
        return formatter.string(from: date)
    }
}

extension PageWords {
    /// The kind of a device that came with the account, by the system it speaks of.
    public func deviceKind(_ arrival: Arrival) -> String {
        arrival_device[arrival.device.components(separatedBy: " · ").last ?? ""] ?? arrival_otherDevice
    }
}

extension Array {
    /// The line at `from` taken to `to`.
    public func moved(_ from: Int, to: Int) -> [Element] {
        var next = self
        next.insert(next.remove(at: from), at: to)
        return next
    }
}

/// A line of a conversation: something said, or a call or a meeting that ended, which stands where it began.
public enum ThreadRow: Identifiable, Sendable, Equatable {
    case said(Message)
    case call(CallRecord)
    case meeting(Meeting, from: Int64, to: Int64)

    public var id: String {
        switch self {
        case .said(let message): message.id
        case .call(let call): "card-\(call.id)"
        case .meeting(let meeting, _, _): "card-\(meeting.id)"
        }
    }

    fileprivate var span: (id: String, from: Int64, to: Int64)? {
        switch self {
        case .said: nil
        case .call(let call): (call.id, call.startedAt, call.endedAt)
        case .meeting(let meeting, let from, let to): (meeting.id, from, to)
        }
    }
}

extension Conversation {
    /// The calls, and the meetings that ended, the oldest first.
    private var cards: [ThreadRow] {
        let held = meetings.compactMap { meeting -> ThreadRow? in
            guard meeting.state == "ended", let from = meeting.startedAt, let to = meeting.endedAt else { return nil }
            return .meeting(meeting, from: from, to: to)
        }
        return (calls.map(ThreadRow.call) + held).sorted { ($0.span?.from ?? 0) < ($1.span?.from ?? 0) }
    }

    /// `messages` and the cards in the order they are read, with what was said in a closed card left out.
    /// `open` has the ids of the calls and meetings whose words are shown.
    public func thread(_ messages: [Message], open: Set<String>) -> [ThreadRow] {
        let oldest = messages.first?.at ?? 0
        // One that began and ended before what was loaded comes with it.
        let waiting = cards.filter { !hasOlder || ($0.span?.to ?? 0) >= oldest }
        if waiting.isEmpty { return messages.map(ThreadRow.said) }
        var rows: [ThreadRow] = []
        var next = 0
        for message in messages {
            while next < waiting.count, (waiting[next].span?.from ?? 0) <= message.at {
                rows.append(waiting[next])
                next += 1
            }
            let folded = waiting.prefix(next).contains { card in
                guard let span = card.span else { return false }
                return message.at <= span.to && !open.contains(span.id)
            }
            if !folded { rows.append(.said(message)) }
        }
        return rows + waiting.dropFirst(next)
    }

    /// The meeting the screen of a call is of: the one going on, else the one it already was of, which is kept
    /// while what closes it is still said, else the one marked.
    public func sitting(_ before: String?) -> String? {
        meetings.first { $0.state == "going" }?.id ?? before ?? meetings.first { $0.state == "planned" }?.id
    }
}
