// The automations, as far as the pages read them (crates/server: automations).

/// `kind` is `sentence`, with `text`, or `compare`, with `field`, `op` and `value`.
public struct Condition: Codable, Sendable, Equatable {
    public var kind: String
    @Lenient public var text: String = ""
    @Lenient public var field: String = ""
    @Lenient public var op: String = ""
    @Lenient public var value: String = ""

    public init(kind: String, text: String = "") {
        self.kind = kind
        self.text = text
    }
}

/// The day by which something has to happen: of a week, 1 is Monday; without `hour`, the end of it.
public struct Missing: Codable, Sendable, Equatable {
    public var every: String
    public var day: Int
    public var hour: Int?

    public init(every: String, day: Int) {
        self.every = every
        self.day = day
    }
}

/// `verdict` is `would`, `maybe` or `no`.
public struct PastEntry: Codable, Sendable, Equatable {
    public var at: Int64
    @Lenient public var title: String = ""
    @Lenient public var verdict: String = ""
}

public struct AutomationPast: Codable, Sendable, Equatable {
    @Lenient public var would: Int = 0
    /// What a bot would have had to judge.
    @Lenient public var maybe: Int = 0
    public var since: Int64?
    /// The latest first.
    @Lenient public var entries: [PastEntry] = []
}

/// One thing a run did; `back` is `undo`, `forget`, `never` or `changed`.
public struct RunEntry: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    @Lenient public var kind: String = ""
    @Lenient public var title: String = ""
    public var itemKind: String?
    public var list: String?
    public var amount: Price?
    @Lenient public var back: String = ""

    public var comesBack: Bool { back == "undo" || back == "forget" }
}

public struct RunBack: Codable, Sendable, Equatable {
    public var seq: Int64
    public var undoneAt: Int64?
    @Lenient public var entries: [RunEntry] = []
}

public struct AutomationRun: Codable, Sendable, Equatable {
    /// Its number, by which it is taken back.
    @Lenient public var seq: Int64 = 0
    public var undoneAt: Int64?
    @Lenient public var at: Int64 = 0
    @Lenient public var state: String = ""
    public var conversationId: String?
    /// Why one that failed did.
    public var reason: String?
}

/// As the server keeps it: only the plan of it (`plan(of:)`) is sent back.
public struct Automation: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    @Lenient public var name: String = ""
    @Lenient public var event: String = ""
    /// What the event must carry.
    public var with: [String: String]?
    public var onlyIf: Condition?
    /// With it, the run is for what did not happen by a day.
    public var missing: Missing?
    /// How long what comes is waited for, to run once with all of it: `tenMinutes`, `hour` or `day`.
    public var gather: String?
    @Lenient public var steps: [PathStep] = []
    /// `always`, `outside` or `never`.
    @Lenient public var ask: String = ""
    @Lenient public var on: Bool = false
    /// A bot proposed it and it waits to be turned on.
    @Lenient public var proposed: Bool = false
    /// The name of the routine that turns off when this one is turned on.
    public var replaces: String?
    /// Why it turned itself off.
    public var off: String?
    @Lenient public var times: Int = 0
    public var lastAt: Int64?
    /// The latest first.
    @Lenient public var runs: [AutomationRun] = []

    public var filters: [String: String] {
        get { with ?? [:] }
        set { with = newValue.isEmpty ? nil : newValue }
    }
}
