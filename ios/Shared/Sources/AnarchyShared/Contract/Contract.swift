// What the server says, as far as the app uses it. The source is web/src/lib/protocol.ts and
// crates/server/src/wire.rs: what is not used is not declared, and what is not declared is ignored.

public struct Me: Codable, Sendable, Equatable {
    public var id: String
    @Lenient public var role: String = ""
}

public struct Person: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    @Lenient public var name: String = ""
    @Lenient public var role: String = ""
    /// The role with a name they were given.
    public var roleId: String?
    /// Absent while the person is here.
    public var seenAt: Int64?
    /// The title of the conversation the person has on screen.
    public var at: String?
}

/// One who is in, as the screens draw them.
public struct PersonFace: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    @Lenient public var name: String = ""
    public var color: String?
    /// When the photo was taken, absent while there is none.
    public var photo: Int64?
}

public struct Mode: Codable, Sendable, Equatable {
    public var personId: String
    public var assistantId: String?
    public var callsMe: String?
    /// Whether the person turned the advanced mode on.
    public var advanced: Bool?
    public var hidesReading: Bool?
}

public struct Agent: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    @Lenient public var name: String = ""
    @Lenient public var role: String = ""
    @Lenient public var shape: String = ""
    @Lenient public var color: String = ""
    @Lenient public var removed: Bool = false
    public var freeSince: Int64?
    /// `claude` or `codex`.
    @Lenient public var engine: String = ""
    @Lenient public var model: String = ""
    /// It starts nothing until then.
    public var pausedUntil: Int64?
    @Lenient public var retired: Bool = false
    @Lenient public var spentUsd: Double = 0
    /// Part of `spentUsd` was worked out from what was processed.
    @Lenient public var spentEstimated: Bool = false
    /// Lent only to be used: it is not changed.
    @Lenient public var useOnly: Bool = false
}

/// A service of models or another tool, with the models a bot may be given of it.
public struct ModelsOf: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    @Lenient public var name: String = ""
    @Lenient public var models: [String] = []
}

/// Every model a bot may be given: by program, by service of models and by other tool.
public struct Models: Codable, Sendable, Equatable {
    @Lenient public var claude: [String] = []
    @Lenient public var codex: [String] = []
    @Lenient public var providers: [ModelsOf] = []
    @Lenient public var tools: [ModelsOf] = []

    public init(claude: [String] = [], codex: [String] = []) {
        self.claude = claude
        self.codex = codex
    }
}

public struct ConversationSummary: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    @Lenient public var title: String = ""
    @Lenient public var agentIds: [String] = []
    @Lenient public var waiting: Int = 0
    /// What was said last, as a list of conversations shows it.
    @Lenient public var latest: String = ""
    @Lenient public var updatedAt: Int64 = 0
    /// Nothing for a loose one.
    public var folderId: String?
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
    @Lenient public var path: String = ""
}

public struct Workspace: Codable, Sendable, Equatable {
    public var me: Me?
    @Lenient public var people: [Person] = []
    @Lenient public var faces: [PersonFace] = []
    public var project: Project?
    /// Every project, whose folders a bot may be given to work in.
    @Lenient public var projects: [Project] = []
    /// Another one means something a bot made is to be asked for again.
    @Lenient public var pagesRev: Int64 = 0
    @Lenient public var agents: [Agent] = []
    @Lenient public var modes: [Mode] = []
    @Lenient public var conversations: [ConversationSummary] = []
    @Lenient public var requests: [Request] = []
    @Lenient public var groups: [BotGroup] = []
    @Lenient public var folders: [Folder] = []
    @Lenient public var live: [Live] = []
    /// The flows that run.
    @Lenient public var runs: [FlowRun] = []
    /// Who has a calendar linked.
    @Lenient public var calendarOf: [String] = []
    /// Another one means the things, or the events, are to be asked for again.
    @Lenient public var itemsRev: Int64 = 0
    /// Another one means what is known of the person is to be asked for again.
    @Lenient public var memoryRev: Int64 = 0
    /// Another one means an automation changed or ran.
    @Lenient public var automationsRev: Int64 = 0
    /// Another one means a linked service changed.
    @Lenient public var connectorsRev: Int64 = 0
    /// Another one means a skill changed.
    @Lenient public var skillsRev: Int64 = 0
    /// Another one means a flow changed.
    @Lenient public var flowsRev: Int64 = 0
    @Lenient public var calendarRev: Int64 = 0
    /// Who has an e-mail account linked.
    @Lenient public var mailOf: [String] = []
    /// Another one means the e-mail is to be asked for again.
    @Lenient public var mailRev: Int64 = 0
    /// Another one means a file or a folder changed.
    @Lenient public var filesRev: Int64 = 0
    /// What a call needs is there.
    @Lenient public var calls: Bool = false
    /// What the other servers of the account have to do with this one.
    public var anywhere: Anywhere?
    /// What the person calls this server.
    public var serverName: String?
    /// Whether somebody chose that name, and it is not only the computer's.
    public var serverNamed: Bool?
    /// `off` or `on`; absent where the server cannot hear and speak.
    public var voice: String?
    public var browser: Bool?
    public var spend: Spend?
    public var models: Models?
    @Lenient public var botsPaused: Bool = false
    public var removal: Removing?
    public var restarting: Restarting?
    public var wasOut: WasOut?
}

/// What was consumed in the month.
public struct Spend: Codable, Sendable, Equatable {
    @Lenient public var usedUsd: Double = 0
    /// Part of it was worked out from tokens.
    @Lenient public var estimated: Bool = false
}

public struct Anywhere: Codable, Sendable, Equatable {
    /// Waits for the owner to say whether it is theirs.
    public var copyAsked: CopyAsked?
    /// Who came with a ticket of the account and waits to be let in, oldest first.
    @Lenient public var arrivals: [Arrival] = []
}

/// Another server of the account, named `label`, asks for the backup kept on this one, of the server `replaces`.
public struct CopyAsked: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    @Lenient public var label: String = ""
    @Lenient public var replaces: String = ""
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
    /// The pieces of answers this message of the person is about.
    @Lenient public var quotes: [Quote] = []
    public var form: ArrivedForm?
}

public struct Attachment: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    public var name: String
    @Lenient public var bytes: Int64 = 0
    /// The message that is this recording written down.
    public var saidIn: String?
}

public struct Conversation: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    @Lenient public var title: String = ""
    @Lenient public var agentIds: [String] = []
    @Lenient public var messages: [Message] = []
    @Lenient public var hasOlder: Bool = false
    @Lenient public var activities: [Activity] = []
    @Lenient public var attachments: [Attachment] = []
    @Lenient public var serviceOffers: [ServiceOffer] = []
    /// The ended calls, the oldest first.
    @Lenient public var calls: [CallRecord] = []
    /// The one marked or going on, and the ended ones, the oldest first.
    @Lenient public var meetings: [Meeting] = []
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
    /// The question about the routines, while the person has not opened the app for a while.
    public var away: Away?
}

public struct Away: Codable, Sendable, Equatable {
    @Lenient public var days: Int = 0
    @Lenient public var routines: Int = 0
    @Lenient public var pausesAt: Int64 = 0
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
    /// The person is asked before it begins.
    @Lenient public var wait: Bool = false
    @Lenient public var ways: [PathWay] = []
}

public struct FlowRun: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    @Lenient public var conversationId: String = ""
    @Lenient public var name: String = ""
    @Lenient public var state: String = ""
    @Lenient public var step: Int = 0
    @Lenient public var steps: [RunStep] = []
    @Lenient public var flowId: String = ""
    /// A step of it waits for the person.
    @Lenient public var waiting: Bool = false
}

/// A summary the server can speak, at `/listen/{id}`.
public struct Piece: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    @Lenient public var title: String = ""
    public var agentId: String?
}
