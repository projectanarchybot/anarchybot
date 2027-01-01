// The widgets there are, and what each asks the person when it is put on the screen.

public enum Bots: Sendable {
    case none, one, oneOrAll
}

public enum Glance: String, CaseIterable, Sendable {
    case ask, bot, team, waiting, day, tasks, habit, medicine, parcel, bill, menu, shopping, board, progress
    case money, week, morning

    public var chooses: Bots {
        switch self {
        case .ask, .bot, .day: .one
        case .waiting, .board, .progress: .oneOrAll
        default: .none
        }
    }

    /// Without any bot it has nothing to say.
    public var needsBot: Bool {
        chooses != .none || self == .team || self == .week || self == .morning
    }

    public var asksText: Bool { self == .waiting || self == .board }

    public var asksMoney: Bool { self == .bill || self == .money || self == .week }

    /// Whether there is anything to ask when it is put on the screen.
    public var asks: Bool { chooses != .none || asksText || asksMoney }

    /// The kinds of things it reads.
    public var reads: Set<String> {
        switch self {
        case .day, .tasks, .board: ["task"]
        case .habit: ["habit"]
        case .medicine: ["medicine"]
        case .parcel: ["parcel"]
        case .bill: ["bill"]
        case .menu: ["meal", "entry"]
        case .shopping: ["entry"]
        default: []
        }
    }

    public var readsAgenda: Bool { self == .day }
}

/// "Todos", where a bot may be chosen.
public let allBots = "all"
