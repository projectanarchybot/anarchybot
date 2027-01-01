// What the server says, as far as the app uses it. The source is web/src/lib/protocol.ts and
// crates/server/src/wire.rs: what is not used is not declared, and what is not declared is ignored.

public struct Me: Codable, Sendable, Equatable {
    public var id: String
    @Lenient public var role: String = ""
}

public struct Person: Codable, Sendable, Equatable {
    public var id: String
    @Lenient public var name: String = ""
}

public struct Mode: Codable, Sendable, Equatable {
    public var personId: String
    public var assistantId: String?
    public var callsMe: String?
    /// Whether the person turned the advanced mode on.
    public var advanced: Bool?
}

public struct Agent: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    @Lenient public var name: String = ""
    @Lenient public var role: String = ""
    @Lenient public var shape: String = ""
    @Lenient public var color: String = ""
    @Lenient public var removed: Bool = false
    public var freeSince: Int64?
}

public struct ConversationSummary: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    @Lenient public var title: String = ""
    @Lenient public var agentIds: [String] = []
    @Lenient public var waiting: Int = 0
    /// What was said last, as a list of conversations shows it.
    @Lenient public var latest: String = ""
    @Lenient public var updatedAt: Int64 = 0
}

public struct Doing: Codable, Sendable, Equatable {
    public var kind: String
    @Lenient public var target: String = ""
}

public struct Approval: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    public var kind: String
    @Lenient public var target: String = ""
    public var command: String?
    public var reason: String?
    @Lenient public var expiresAt: Int64 = 0
    public var answer: String?
    /// Asked every time: "always" would promise nothing.
    @Lenient public var eachTime: Bool = false
}

public struct Request: Codable, Sendable, Equatable {
    public var conversationId: String
    public var messageId: String
    public var agentId: String
    @Lenient public var at: Int64 = 0
    /// What it is about, in a few words.
    @Lenient public var title: String = ""
    public var approval: Approval
}

public struct Activity: Codable, Sendable, Equatable {
    public var agentId: String
    public var state: String
    public var since: Int64?
    public var step: Doing?
    @Lenient public var writing: Bool = false
    public var message: String?
}

public struct Live: Codable, Sendable, Equatable {
    public var conversationId: String
    public var activity: Activity
}

public struct Project: Codable, Sendable, Equatable {
    public var id: String
}

public struct Workspace: Codable, Sendable, Equatable {
    public var me: Me?
    @Lenient public var people: [Person] = []
    public var project: Project?
    @Lenient public var agents: [Agent] = []
    @Lenient public var modes: [Mode] = []
    @Lenient public var conversations: [ConversationSummary] = []
    @Lenient public var requests: [Request] = []
    @Lenient public var live: [Live] = []
    /// The flows that run.
    @Lenient public var runs: [FlowRun] = []
    /// Who has a calendar linked.
    @Lenient public var calendarOf: [String] = []
    /// Another one means the things, or the events, are to be asked for again.
    @Lenient public var itemsRev: Int64 = 0
    @Lenient public var calendarRev: Int64 = 0
    /// What a call needs is there.
    @Lenient public var calls: Bool = false
}

public struct Step: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    public var kind: String
    @Lenient public var target: String = ""
    @Lenient public var status: String = ""
    public var tookMs: Int64?
}

public struct Asked: Codable, Sendable, Equatable {
    public var agentId: String
    @Lenient public var task: String = ""
    public var insteadOf: String?
}

public struct Message: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    /// Absent when the person wrote it.
    public var agentId: String?
    @Lenient public var at: Int64 = 0
    @Lenient public var text: String = ""
    @Lenient public var steps: [Step] = []
    public var approval: Approval?
    @Lenient public var open: Bool = false
    public var readBy: String?
    public var routine: String?
    public var app: String?
    public var asked: Asked?
    /// Who wrote it, when it was one of the people and not the owner.
    public var by: String?
    /// What the answer suggests the person ask next.
    public var next: String?
}

public struct Attachment: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    public var name: String
}

public struct Conversation: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    @Lenient public var title: String = ""
    @Lenient public var agentIds: [String] = []
    @Lenient public var messages: [Message] = []
    @Lenient public var hasOlder: Bool = false
    @Lenient public var activities: [Activity] = []
    @Lenient public var attachments: [Attachment] = []
}

public struct Older: Codable, Sendable, Equatable {
    @Lenient public var messages: [Message] = []
    @Lenient public var hasOlder: Bool = false
}

public struct Ready: Codable, Sendable, Equatable {
    public var conversationId: String
    @Lenient public var title: String = ""
    public var agentId: String
    @Lenient public var at: Int64 = 0
    /// The bot changed files in it.
    @Lenient public var files: Bool = false
}

public struct Coming: Codable, Sendable, Equatable {
    public var agentId: String
    @Lenient public var name: String = ""
    @Lenient public var at: Int64 = 0
}

public struct Home: Codable, Sendable, Equatable {
    @Lenient public var callsMe: String = ""
    @Lenient public var ready: [Ready] = []
    @Lenient public var coming: [Coming] = []
    /// The numbers the person chose to follow in the week.
    @Lenient public var week: [WeekNumber] = []
}

public struct WeekNumber: Codable, Sendable, Equatable {
    @Lenient public var label: String = ""
    public var done: Int64?
    @Lenient public var of: Int64 = 0
    /// Present when it is money, in cents.
    public var currency: String?
}

public struct RunStep: Codable, Sendable, Equatable {
    public var agentId: String?
    @Lenient public var task: String = ""
    public var title: String?
    @Lenient public var state: String = ""
}

public struct FlowRun: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    @Lenient public var conversationId: String = ""
    @Lenient public var name: String = ""
    @Lenient public var state: String = ""
    @Lenient public var step: Int = 0
    @Lenient public var steps: [RunStep] = []
}

/// When a routine runs, as much of it as a widget looks at.
public struct When: Codable, Sendable, Equatable {
    @Lenient public var kind: String = ""
    /// `HH:MM`.
    @Lenient public var at: String = ""
    public var monthDay: Int?
}

public struct Run: Codable, Sendable, Equatable {
    @Lenient public var at: Int64 = 0
    @Lenient public var status: String = ""
    @Lenient public var conversationId: String = ""
    /// It found nothing to say.
    @Lenient public var quiet: Bool = false
}

public struct Routine: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    @Lenient public var name: String = ""
    @Lenient public var agentId: String = ""
    @Lenient public var on: Bool = false
    public var `when`: When
    /// Present in one that only watches.
    public var watch: Value?
    @Lenient public var runs: [Run] = []
}

/// A summary the server can speak, at `/listen/{id}`.
public struct Piece: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    @Lenient public var title: String = ""
    public var agentId: String?
}
