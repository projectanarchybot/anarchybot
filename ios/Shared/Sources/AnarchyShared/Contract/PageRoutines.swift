// The routines and what the bots left for later, as their page reads them (crates/server: routines).

/// When a routine runs: `clock`, `every` or `call`. The hour is `HH:MM` and the days go from Monday, 1.
public struct When: Codable, Sendable, Equatable {
    public var kind: String
    public var days: [Int]
    public var at: String
    /// More hours of the same days, sent back as they came.
    public var also: [String]
    public var monthDay: Int?
    /// With `monthDay`, once a year, in this month.
    public var month: Int?
    public var minutes: Int
    /// Of `every`, with `to`: it runs only between these.
    public var from: String?
    public var to: String?
    /// What a newer server says of it, for which this app has no name.
    var unknown: [String: Value] = [:]

    public init(
        kind: String, days: [Int] = [], at: String = "", monthDay: Int? = nil, minutes: Int = 0
    ) {
        self.kind = kind
        self.days = days
        self.at = at
        also = []
        self.monthDay = monthDay
        self.minutes = minutes
    }

    public init(from decoder: any Decoder) throws {
        var said = try [String: Value](from: decoder)
        kind = said.removeValue(forKey: "kind")?.string ?? ""
        days = said.removeValue(forKey: "days")?.items.compactMap(\.int) ?? []
        at = said.removeValue(forKey: "at")?.string ?? ""
        also = said.removeValue(forKey: "also")?.items.compactMap(\.string) ?? []
        monthDay = said.removeValue(forKey: "monthDay")?.int
        month = said.removeValue(forKey: "month")?.int
        minutes = said.removeValue(forKey: "minutes")?.int ?? 0
        from = said.removeValue(forKey: "from")?.string
        to = said.removeValue(forKey: "to")?.string
        unknown = said
    }

    public func encode(to encoder: any Encoder) throws {
        try Value.object(said).encode(to: encoder)
    }

    /// All there is to say of it, and nothing of what it has not.
    var said: [String: Value] {
        var said = unknown
        said["kind"] = .text(kind)
        if !days.isEmpty { said["days"] = .list(days.map { .number(Int64($0)) }) }
        if !at.isEmpty { said["at"] = .text(at) }
        if !also.isEmpty { said["also"] = .list(also.map(Value.text)) }
        said["monthDay"] = monthDay.map { .number(Int64($0)) }
        said["month"] = month.map { .number(Int64($0)) }
        if minutes != 0 { said["minutes"] = .number(Int64(minutes)) }
        said["from"] = from.map(Value.text)
        said["to"] = to.map(Value.text)
        return said
    }
}

/// What is looked at by code before it runs.
public struct Check: Codable, Sendable, Equatable {
    public var when: String
    @Lenient public var of: String = ""

    public init(when: String, of: String = "") {
        self.when = when
        self.of = of
    }
}

public struct Price: Codable, Sendable, Equatable {
    public var cents: Int64
    public var currency: String

    public init(cents: Int64, currency: String) {
        self.cents = cents
        self.currency = currency
    }
}

public struct Watch: Codable, Sendable, Equatable {
    public var kind: String
    public var lookFor: String?
    public var below: Price?
    public var subject: String?
    public var detail: String?

    public init(kind: String, detail: String? = nil) {
        self.kind = kind
        self.detail = detail
    }
}

public struct WatchState: Codable, Sendable, Equatable {
    public var price: Price?
    public var looked: Int64?
    public var changed: Int64?
    public var trouble: String?
}

public struct Run: Codable, Sendable, Equatable {
    @Lenient public var at: Int64 = 0
    @Lenient public var status: String = ""
    public var tookMs: Int64?
    @Lenient public var conversationId: String = ""
    /// It found nothing to say.
    @Lenient public var quiet: Bool = false
}

/// What the person decides of it goes back as it came; the rest the server alone knows.
public struct Routine: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    @Lenient public var name: String = ""
    @Lenient public var agentId: String = ""
    @Lenient public var on: Bool = false
    public var `when`: When
    /// Present in one that only watches.
    public var watch: Watch?
    /// The latest first.
    @Lenient public var runs: [Run] = []
    public var flowId: String?
    @Lenient public var task: String = ""
    @Lenient public var zone: String = ""
    @Lenient public var `where`: String = ""
    public var until: String?
    @Lenient public var onlyNews: Bool = false
    @Lenient public var ring: Bool = false
    public var check: Check?
    /// The other bots that do it too.
    @Lenient public var also: [String] = []
    public var missed: String?
    @Lenient public var remember: Bool = false
    public var perDay: Int?
    /// What it does while the run before is still going; absent waits.
    public var overlap: String?
    public var next: Int64?
    /// Why it turned itself off.
    public var off: String?
    public var state: WatchState?
    /// Chosen on the web, and sent back as they came: the model of its runs and the minutes one may take.
    public var model: Value?
    public var maxMinutes: Int?
}

/// The routines or the automations; `public` says whether what is called reaches this server from outside.
public struct Listed<Element: Codable & Sendable & Equatable>: Codable, Sendable, Equatable {
    @Lenient public var list: [Element] = []
    @Lenient public var `public`: Bool = false
    /// What of the person's an automation can listen to.
    @Lenient public var watches: [OwnThing] = []
    @Lenient public var places: [OwnThing] = []
}

/// A page or price being watched (`kind`), or a place the person marked.
public struct OwnThing: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    @Lenient public var name: String = ""
    @Lenient public var kind: String = ""
}

/// What a bot is still to come back to. Without `when`, it returns at `until`.
public struct Wait: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    @Lenient public var conversationId: String = ""
    @Lenient public var agentId: String = ""
    public var `when`: String?
    @Lenient public var of: String = ""
    @Lenient public var note: String = ""
    @Lenient public var until: Int64 = 0
}

/// The address of a routine called from outside and its secret, told once.
public struct CallAddress: Codable, Sendable, Equatable {
    @Lenient public var url: String = ""
    @Lenient public var secret: String = ""
}
