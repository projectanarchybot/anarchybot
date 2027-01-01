// What a widget keeps on the device: the choices of each, the things read for them and what was pressed
// and has not got there yet.

/// What was chosen for one widget, on the server and by the person it was chosen for.
public struct Picked: Codable, Sendable, Equatable {
    public var server: String
    public var person: String
    public var bot: String?
    public var text: Bool
    public var money: Bool

    public init(server: String, person: String, bot: String? = nil, text: Bool = true, money: Bool = false) {
        self.server = server
        self.person = person
        self.bot = bot
        self.text = text
        self.money = money
    }
}

public struct Fetched: Codable, Sendable, Equatable {
    public var server = ""
    public var person = ""
    public var items: [String: [Item]] = [:]
    public var agenda = Agenda()
    public var at: Int64 = 0
    public var spent: Spent?
    /// The numbers of the week, empty when none was chosen; nothing while they were not read.
    public var week: [WeekNumber]?
    public var routines: [Routine]?
    /// The summaries the server can speak.
    public var heard: [Piece] = []

    public init(
        server: String = "", person: String = "", items: [String: [Item]] = [:], agenda: Agenda = Agenda(),
        at: Int64 = 0, spent: Spent? = nil, week: [WeekNumber]? = nil, routines: [Routine]? = nil,
        heard: [Piece] = []
    ) {
        self.server = server
        self.person = person
        self.items = items
        self.agenda = agenda
        self.at = at
        self.spent = spent
        self.week = week
        self.routines = routines
        self.heard = heard
    }

    /// With what was read now put over it: each widget reads only its own.
    func refreshed(with new: Fetched) -> Fetched {
        guard server == new.server, person == new.person else { return new }
        var whole = new
        whole.items = items.merging(new.items) { _, fresh in fresh }
        whole.spent = new.spent ?? spent
        whole.week = new.week ?? week
        whole.routines = new.routines ?? routines
        if new.agenda == Agenda() { whole.agenda = agenda }
        return whole
    }
}

/// What a month spent, and the most it may, in cents.
public struct Spent: Codable, Sendable, Equatable {
    @Lenient public var currency: String = ""
    @Lenient public var total: Int64 = 0
    public var ceiling: Int64?
    /// `YYYY-MM`.
    @Lenient public var month: String = ""

    public init(currency: String = "", total: Int64 = 0, ceiling: Int64? = nil, month: String = "") {
        self.currency = currency
        self.total = total
        self.ceiling = ceiling
        self.month = month
    }
}

/// What a button does. `done` and `undone` of a thing, a line `add`ed, `later`, or a yes to a request.
public enum Deed: String, Codable, Sendable {
    case done, undone, add, later, yes
}

public struct Act: Codable, Sendable, Equatable {
    public var deed: Deed
    /// The thing, or the request. For lines added, the lines, so that others are another act.
    public var target: String
    public var kind: String
    /// The version the thing was at when it was pressed.
    public var version: Int
    /// Which dose of a medicine, `HH:MM`.
    public var at: String?
    public var title: String
    public var list: String

    public init(
        deed: Deed, target: String, kind: String = "", version: Int = 0, at: String? = nil, title: String = "",
        list: String = ""
    ) {
        self.deed = deed
        self.target = target
        self.kind = kind
        self.version = version
        self.at = at
        self.title = title
        self.list = list
    }

    /// Pressed twice, it is the same one.
    public var key: String { "\(deed.rawValue):\(target):\(at ?? "")" }

    /// Lines said to be put on the list of shopping, one for each.
    public static func listed(_ said: String, on entries: [Item], _ words: any Words) -> Act {
        let lines = said.trimmingCharacters(in: .whitespacesAndNewlines)
        let list = shoppingList(entries, words)
        return Act(deed: .add, target: lines, kind: "entry", title: lines, list: list)
    }
}

/// An act waiting for the server: whose it is, and when it was pressed.
public struct Pending: Codable, Sendable, Equatable {
    public var server: String
    public var person: String
    public var act: Act
    public var made: Int64

    public init(server: String, person: String, act: Act, made: Int64) {
        self.server = server
        self.person = person
        self.act = act
        self.made = made
    }
}
