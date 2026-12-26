// What a week of the agenda shows: the events of the calendars and the things kept that have a date, as
// web/src/agenda/week.ts.
import Foundation

/// Each calendar has one, in the order they were linked. Violet is of the things kept here.
public let calendarTones = ["blue", "orange", "green", "pink", "yellow"]
public let ourTone = "violet"
/// The things kept here, among the calendars a device may hide.
public let ourCalendar = "ours"

public struct Booked: Sendable, Equatable, Identifiable {
    public var id: String
    public var title: String
    public var tone: String
    public var startAt: Int64
    public var endAt: Int64
    /// The first and last day.
    public var day: String
    public var until: String
    public var allDay: Bool
    public var event: CalendarEvent?
    public var item: Item?
}

/// What the server answered, leaving out what the person hid, the earliest first.
public func entries(
    of agenda: Agenda, calendars: [LinkedCalendar], unshown: Set<String>, calendar: Calendar = .current
) -> [Booked] {
    let midnight = { (day: String) in
        Days.date(day, calendar).map { Int64($0.timeIntervalSince1970 * 1000) } ?? 0
    }
    let events = agenda.events.filter { !unshown.contains($0.calendarId) }.map { event in
        let index = calendars.firstIndex { $0.id == event.calendarId } ?? 0
        let first = event.day ?? Days.text(at: event.startAt, calendar)
        return Booked(
            id: event.id, title: event.title, tone: calendarTones[index % calendarTones.count],
            startAt: event.day == nil ? event.startAt : midnight(first), endAt: event.endAt, day: first,
            until: event.until ?? first, allDay: event.day != nil, event: event)
    }
    let ours = (unshown.contains(ourCalendar) ? [] : agenda.items).compactMap { item -> Booked? in
        guard let day = item.day else { return nil }
        let start = item.dueAt ?? midnight(day)
        return Booked(
            id: "item-\(item.id)", title: item.title, tone: ourTone, startAt: start, endAt: start + 3_600_000,
            day: day, until: day, allDay: item.dueAt == nil, item: item)
    }
    return (events + ours).sorted { ($0.startAt, $0.title) < ($1.startAt, $1.title) }
}

/// What a bot asks to do with an event, out of what the server shows the person of it: what, its title and when.
public struct Proposed: Sendable, Equatable {
    public enum Change: String, Sendable {
        case add, change, remove
    }

    public var change: Change
    public var title: String
    public var day: String
    /// Only when it has an hour.
    public var at: Int64?

    public init?(_ command: String, calendar: Calendar = .current) {
        let lines = command.split(separator: "\n", omittingEmptySubsequences: false).map(String.init)
        guard lines.count >= 3 else { return nil }
        let time = lines[2].split(separator: " ").map(String.init)
        // "2026-12-24 14:00 to 2026-12-24 15:00", or without the hours.
        guard let first = time.first, Days.date(first, calendar) != nil, time.contains("to") else { return nil }
        change = lines[0].hasPrefix("Add") ? .add : lines[0].hasPrefix("Remove") ? .remove : .change
        title = lines[1]
        day = first
        at = time.count > 1 && time[1] != "to" ? Days.moment(first, time[1], calendar) : nil
    }
}
