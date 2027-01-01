// The calls that ended, the meetings of a group and who waits at the door of the account: what the server
// tells of them and what is asked about them, as web/src/lib/protocol.ts declares it.
import Foundation

/// A call that ended, as its conversation shows it.
public struct CallRecord: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    public var agentId: String
    @Lenient public var startedAt: Int64 = 0
    @Lenient public var endedAt: Int64 = 0
    /// Absent when too little was said for one.
    public var summary: String?
    /// The titles of what was made during it.
    @Lenient public var arranged: [String] = []
}

public struct MeetingBot: Codable, Sendable, Equatable {
    public var agentId: String
    /// It did not answer in its turn, or was not ready in time.
    @Lenient public var missed: Bool = false
    /// The first task of theirs that is open.
    public var task: String?
}

public struct Topic: Codable, Sendable, Equatable, Identifiable {
    public var id: Int64
    @Lenient public var title: String = ""
    public var agentId: String?
    @Lenient public var minutes: Int = 0
    /// `done`, `now` or `next`.
    @Lenient public var state: String = ""
}

public struct MeetingPoint: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    /// `decided`, `task` or `open`, which only the person can settle.
    public var kind: String
    @Lenient public var text: String = ""
    public var agentId: String?
    /// `YYYY-MM-DD`.
    public var due: String?
    @Lenient public var topic: String = ""
    @Lenient public var options: [String] = []
    /// The switch of a task.
    @Lenient public var kept: Bool = false
    @Lenient public var confirmed: Bool = false
}

public struct Figure: Codable, Sendable, Equatable {
    @Lenient public var label: String = ""
    @Lenient public var value: String = ""
    public var note: String?
    public var tone: String?
    /// Of a line of a list to tick, which has no label.
    @Lenient public var text: String = ""
    @Lenient public var done: Bool = false
}

/// One thing a bot puts on the screen of a meeting. What each kind has not is left empty.
public struct MeetingShown: Codable, Sendable, Equatable {
    public var kind: String
    public var title: String?
    @Lenient public var text: String = ""
    @Lenient public var columns: [String] = []
    @Lenient public var rows: [[String]] = []
    /// Of a chart: a name and a number each.
    @Lenient public var points: [[Value]] = []
    @Lenient public var items: [Figure] = []
    /// Of a picture.
    public var alt: String?

    /// The lines of a table or of a chart, as text.
    public func rows(of kind: String) -> [[String]] {
        guard kind == "chart" else { return ([columns] + rows).filter { !$0.isEmpty } }
        return points.map { point in point.map(\.said) }
    }
}

extension Value {
    /// What a cell of a chart says.
    fileprivate var said: String {
        switch self {
        case .text(let text): text
        case .number(let number): String(number)
        case .decimal(let number): String(number)
        default: ""
        }
    }
}

public struct Meeting: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    public var conversationId: String
    @Lenient public var title: String = ""
    /// The bot that conducts it and writes what was said.
    public var chair: String
    /// `planned`, `going` or `ended`.
    public var state: String
    @Lenient public var toBoard: Bool = false
    /// `once`, `week` or `day`.
    @Lenient public var every: String = ""
    /// Monday is 1.
    @Lenient public var weekday: Int = 0
    /// `HH:MM`, empty when no hour was set.
    @Lenient public var at: String = ""
    public var turnLimit: Int?
    /// A question to the person waits for their answer.
    @Lenient public var asking: Bool = false
    @Lenient public var bots: [MeetingBot] = []
    @Lenient public var topics: [Topic] = []
    @Lenient public var points: [MeetingPoint] = []
    /// Who asked to speak.
    @Lenient public var hands: [String] = []
    public var speaker: String?
    @Lenient public var shown: [MeetingShown] = []
    public var summary: String?
    public var firstMessage: String?
    public var startedAt: Int64?
    public var endedAt: Int64?
    /// Another one ended in this conversation before.
    @Lenient public var previous: Bool = false
    /// About how many requests it takes.
    @Lenient public var requests: Int = 0

    init(id: String, conversationId: String, chair: String, state: String) {
        self.id = id
        self.conversationId = conversationId
        self.chair = chair
        self.state = state
    }
}

/// A topic as it is written: the server refuses any other key.
public struct TopicEdit: Codable, Sendable, Equatable {
    /// Absent for a new one.
    public var id: Int64?
    public var title: String
    public var agentId: String?
    public var minutes: Int

    public init(id: Int64?, title: String, agentId: String?, minutes: Int) {
        self.id = id
        self.title = title
        self.agentId = agentId
        self.minutes = minutes
    }
}

/// What the person decides about a meeting. All but the limit must be said.
public struct MeetingEdit: Codable, Sendable, Equatable {
    public var bots: [String]
    public var topics: [TopicEdit]
    public var toBoard: Bool
    public var every: String
    public var weekday: Int
    public var at: String
    public var turnLimit: Int?

    public init(
        bots: [String], topics: [TopicEdit], toBoard: Bool, every: String, weekday: Int, at: String, turnLimit: Int?
    ) {
        self.bots = bots
        self.topics = topics
        self.toBoard = toBoard
        self.every = every
        self.weekday = weekday
        self.at = at
        self.turnLimit = turnLimit
    }
}

/// Who came with a ticket of the account and waits to be let in.
public struct Arrival: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    /// What the device says it is, its system last.
    @Lenient public var device: String = ""
    public var near: String?

    init(id: String, device: String) {
        self.id = id
        self.device = device
    }
}

let meetingCommandsSent = [
    "meetingPlan", "meetingSave", "meetingStart", "meetingPass", "meetingEnd", "meetingKeep", "meetingConfirm",
]

extension Command {
    private static func meeting(_ type: String, _ id: String, _ more: [String: Value] = [:]) -> Command {
        Command(type: type, fields: more.merging(["id": .text(id)]) { _, ours in ours })
    }

    public static func meetingPlan(_ conversationId: String, zone: String) -> Command {
        Command(type: "meetingPlan", fields: ["conversationId": .text(conversationId), "zone": .text(zone)])
    }

    public static func meetingSave(_ id: String, _ edit: MeetingEdit) -> Command {
        meeting("meetingSave", id, ["edit": Value(of: edit)])
    }

    /// Begins it in writing: by voice, the call begins it.
    public static func meetingStart(_ id: String) -> Command { meeting("meetingStart", id) }

    /// The turn of a meeting goes on to the next.
    public static func meetingPass(_ id: String) -> Command { meeting("meetingPass", id) }

    public static func meetingEnd(_ id: String) -> Command { meeting("meetingEnd", id) }

    public static func meetingKeep(_ id: String, point: String, kept: Bool) -> Command {
        meeting("meetingKeep", id, ["point": .text(point), "kept": .flag(kept)])
    }

    public static func meetingConfirm(_ id: String) -> Command { meeting("meetingConfirm", id) }

    public static func answerArrival(_ id: String, yes: Bool) -> Command {
        meeting("answerArrival", id, ["yes": .flag(yes)])
    }
}
