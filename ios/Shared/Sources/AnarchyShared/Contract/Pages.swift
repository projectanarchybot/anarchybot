// What the pages opened from the apps read: the things kept and the calendars. As web/src/lib/protocol.ts, with
// only what the app shows.

/// How many things the server gives at a time.
let pageOfThings = 100

/// Where a task stands on the board, in the order of the columns.
public let stages = ["todo", "doing", "waiting", "done"]

public struct Progress: Codable, Sendable, Equatable {
    @Lenient public var done: Int = 0
    @Lenient public var total: Int = 0
}

/// A thing kept: a task, a reminder, an appointment, a bill.
public struct Item: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    @Lenient public var kind: String = ""
    /// Empty when in none.
    @Lenient public var list: String = ""
    @Lenient public var title: String = ""
    @Lenient public var text: String = ""
    @Lenient public var data: Value = .absent
    /// `YYYY-MM-DD`.
    public var day: String?
    /// Only when it has an hour.
    public var dueAt: Int64?
    public var doneAt: Int64?
    @Lenient public var createdAt: Int64 = 0
    /// Nothing when it is of the whole house.
    public var owner: String?
    @Lenient public var version: Int = 0
    public var conversationId: String?
    public var stage: String?
    /// Where it sits in its column.
    public var position: String?
    /// How it comes back, when it does.
    public var `repeat`: Value?
    public var agentId: String?
    public var progress: Progress?
    /// The name of who noted it.
    public var madeBy: String?
    /// Told again until marked.
    public var insist: Bool?
    /// When a bot calls about it.
    public var ring: String?
}

/// One time of an event of a calendar. One of whole days has `day` and `until`.
public struct CalendarEvent: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    @Lenient public var calendarId: String = ""
    @Lenient public var calendar: String = ""
    @Lenient public var title: String = ""
    public var place: String?
    public var notes: String?
    @Lenient public var startAt: Int64 = 0
    @Lenient public var endAt: Int64 = 0
    public var day: String?
    public var until: String?
    @Lenient public var repeats: Bool = false
    @Lenient public var editable: Bool = false
}

public struct LinkedCalendar: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    /// `ics` is only read; `caldav` takes events too.
    @Lenient public var kind: String = ""
    @Lenient public var name: String = ""
    @Lenient public var host: String = ""
    public var error: String?
}

/// What a page of days shows.
public struct Agenda: Codable, Sendable, Equatable {
    @Lenient public var items: [Item] = []
    @Lenient public var events: [CalendarEvent] = []

    public init(items: [Item] = [], events: [CalendarEvent] = []) {
        self.items = items
        self.events = events
    }
}
