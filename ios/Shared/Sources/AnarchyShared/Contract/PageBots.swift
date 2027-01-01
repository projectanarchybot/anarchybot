// What the page of a bot keeps besides its profile, what a file of bots brings, and the voice it speaks with
// (crates/server: trusting, deeds, sharing and voice). As web/src/lib/protocol.ts, with only what the app shows.

/// Every command of the page of a bot and of what is shared of it.
let botCommandsSent = [
    "trust", "setTrust", "appTools", "payAlone", "botPeople", "setBotPeople", "deeds", "undoDeed", "madeBy",
    "botFile", "readBots", "acceptBots", "duplicateBot", "hide", "arrange", "voice", "voiceInstall", "voiceCancel",
    "putRole", "removeRole",
]

/// The order the person keeps, as far as the app reads it: what is out of the lists, what is pinned of what the
/// bots made, and the way they have the program.
public struct Arrangement: Codable, Sendable, Equatable {
    @Lenient public var hidden: [String] = []
    @Lenient public var made: [String] = []
    public var way: OwnWay?

    public init(hidden: [String] = [], made: [String] = [], way: OwnWay? = nil) {
        self.hidden = hidden
        self.made = made
        self.way = way
    }
}

/// Only what somebody chose: what is absent is as the level of the bot says.
public struct Trust: Codable, Sendable, Equatable {
    @Lenient public var areas: [String: String] = [:]
    /// The only sites it may open. Absent: any.
    public var sites: [String]?
    @Lenient public var apps: [String: String] = [:]
    /// The tools of each app marked as spending credits, or not.
    public var spends: [String: [String: Bool]]?

    public init(
        areas: [String: String] = [:], sites: [String]? = nil, apps: [String: String] = [:],
        spends: [String: [String: Bool]]? = nil
    ) {
        self.areas = areas
        self.sites = sites
        self.apps = apps
        self.spends = spends
    }
}

/// A tool of a linked app, with whether it spends credits when nobody marked it.
public struct AppTool: Codable, Sendable, Equatable, Identifiable {
    public var name: String
    @Lenient public var spends: Bool = false

    public var id: String { name }
}

public struct PayChoice: Codable, Sendable, Equatable {
    public var currency: String
    @Lenient public var eachLimit: Int64 = 0
    @Lenient public var dayLimit: Int64 = 0

    public init(currency: String, eachLimit: Int64, dayLimit: Int64) {
        self.currency = currency
        self.eachLimit = eachLimit
        self.dayLimit = dayLimit
    }
}

/// Nothing chosen: paying is always with the person.
public struct PayAlone: Codable, Sendable, Equatable {
    public var choice: PayChoice?

    public init(choice: PayChoice? = nil) {
        self.choice = choice
    }
}

public struct BotUser: Codable, Sendable, Equatable {
    public var id: String
    @Lenient public var changes: Bool = false

    public init(id: String, changes: Bool = false) {
        self.id = id
        self.changes = changes
    }
}

/// Who uses a bot; `audience` is `mine`, `everybody` or `chosen`, and `sets` says who may change it.
public struct BotPeople: Codable, Sendable, Equatable {
    public var owner: String?
    @Lenient public var sets: Bool = false
    @Lenient public var audience: String = ""
    @Lenient public var people: [BotUser] = []

    public init(audience: String = "mine", people: [BotUser] = []) {
        self.audience = audience
        self.people = people
    }
}

/// One thing a bot did, and what can still be done about it: `undo`, `forget`, `never` or `undone`.
public struct BotDeed: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    public var agentId: String?
    @Lenient public var at: Int64 = 0
    @Lenient public var kind: String = ""
    @Lenient public var title: String = ""
    public var cause: String?
    @Lenient public var back: String = ""

    public init(
        id: String, agentId: String? = nil, kind: String = "", title: String = "", cause: String? = nil,
        back: String = "never"
    ) {
        self.id = id
        self.agentId = agentId
        self.kind = kind
        self.title = title
        self.cause = cause
        self.back = back
    }
}

/// Something a bot made: a `page`, a `text` or a `photo`.
public struct Made: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    public var kind: String
    @Lenient public var title: String = ""
    @Lenient public var at: Int64 = 0
    public var conversationId: String?

    public init(id: String, kind: String, title: String = "") {
        self.id = id
        self.kind = kind
        self.title = title
    }
}

/// One of the files the person chose, by its path inside what they chose.
public struct BotSource: Codable, Sendable, Equatable {
    public var path: String
    public var text: String

    public init(path: String, text: String) {
        self.path = path
        self.text = text
    }
}

public struct ShownSkill: Codable, Sendable, Equatable {
    public var name: String
    @Lenient public var about: String = ""
    @Lenient public var text: String = ""
    @Lenient public var files: [String] = []
}

/// A routine, which has times, or an automation, which has what sets it off.
public struct ShownTask: Codable, Sendable, Equatable {
    public var name: String
    public var `when`: When?
    public var event: String?
    @Lenient public var tasks: [String] = []
}

public struct ShownBot: Codable, Sendable, Equatable {
    public var name: String
    @Lenient public var role: String = ""
    @Lenient public var shape: String = ""
    @Lenient public var color: String = ""
    @Lenient public var way: String = ""
    @Lenient public var skills: [ShownSkill] = []
    @Lenient public var routines: [ShownTask] = []
    @Lenient public var automations: [ShownTask] = []
}

/// What the chosen files bring, whole; `problem` says why nothing of them can be.
public struct BotsRead: Codable, Sendable, Equatable {
    public var problem: String?
    @Lenient public var bots: [ShownBot] = []
    @Lenient public var skills: [ShownSkill] = []
    /// What another program kept about the person, as text.
    @Lenient public var memories: String = ""
    @Lenient public var ignored: [String] = []
    @Lenient public var hidden: Bool = false
    @Lenient public var long: Bool = false
}

/// The file of bots the server wrote, with how much of each would go along.
public struct BotDownload: Codable, Sendable, Equatable {
    @Lenient public var skills: Int = 0
    @Lenient public var tasks: Int = 0
    @Lenient public var name: String = ""
    @Lenient public var text: String = ""
}

/// One part of the voice: `hearing`, `speaking`, `live` or `english`.
public struct VoicePart: Codable, Sendable, Equatable {
    public var kind: String
    @Lenient public var bytes: Int64 = 0
}

/// `state` is `off`, `installing`, `on` or `unable`.
public struct VoiceStatus: Codable, Sendable, Equatable {
    @Lenient public var state: String = ""
    @Lenient public var parts: [VoicePart] = []
    @Lenient public var done: Int64 = 0
    @Lenient public var total: Int64 = 0
    public var why: String?
    public var failed: String?
}

private func bots(_ type: String, _ fields: [String: Value?] = [:]) -> Command {
    Command(type: type, fields: fields.compactMapValues { $0 })
}

extension Command {
    static func trust(_ agentId: String) -> Command { bots("trust", ["agentId": .text(agentId)]) }

    public static func setTrust(_ agentId: String, _ trust: Trust) -> Command {
        bots("setTrust", ["agentId": .text(agentId), "trust": Value(of: trust)])
    }

    public static func appTools(_ agentId: String, connectorId: String) -> Command {
        bots("appTools", ["agentId": .text(agentId), "connectorId": .text(connectorId)])
    }

    static func payAlone(_ agentId: String) -> Command { bots("payAlone", ["agentId": .text(agentId)]) }

    static func botPeople(_ agentId: String) -> Command { bots("botPeople", ["agentId": .text(agentId)]) }

    public static func setBotPeople(_ agentId: String, _ use: BotPeople) -> Command {
        bots(
            "setBotPeople",
            ["agentId": .text(agentId), "audience": .text(use.audience), "people": Value(of: use.people)])
    }

    static func deeds(_ agentId: String) -> Command { bots("deeds", ["agentId": .text(agentId)]) }

    public static func undoDeed(_ id: String) -> Command { bots("undoDeed", ["id": .text(id)]) }

    static func madeBy(_ agentId: String) -> Command { bots("madeBy", ["agentId": .text(agentId)]) }

    /// Also asked for what it says would go along with a copy.
    public static func botFile(_ agentIds: [String], skills: Bool = true, tasks: Bool = true) -> Command {
        bots(
            "botFile",
            ["agentIds": .list(agentIds.map(Value.text)), "skills": .flag(skills), "tasks": .flag(tasks)])
    }

    /// What the files the person chose would bring, with nothing of it kept yet.
    public static func readBots(_ files: [BotSource]) -> Command { bots("readBots", ["files": Value(of: files)]) }

    /// `chosen` counts over the bots first and then the skills of nobody; `agentId` is of the first bot.
    public static func acceptBots(_ files: [BotSource], chosen: [Int], agentId: String) -> Command {
        bots(
            "acceptBots",
            ["files": Value(of: files), "chosen": Value(of: chosen), "agentId": .text(agentId)])
    }

    public static func duplicateBot(_ agentId: String, newId: String, skills: Bool, tasks: Bool) -> Command {
        bots(
            "duplicateBot",
            ["agentId": .text(agentId), "newId": .text(newId), "skills": .flag(skills), "tasks": .flag(tasks)])
    }

    /// Out of the lists, or back in them.
    public static func hide(_ agentIds: [String], hidden: Bool) -> Command {
        bots("hide", ["agentIds": .list(agentIds.map(Value.text)), "hidden": .flag(hidden)])
    }

    public static func pinMade(_ id: String, _ pinned: Bool) -> Command {
        bots("arrange", ["kind": "made", "id": .text(id), "pinned": .flag(pinned)])
    }

    static func voice() -> Command { bots("voice") }

    public static func voiceInstall(english: Bool) -> Command { bots("voiceInstall", ["english": .flag(english)]) }

    public static func voiceCancel() -> Command { bots("voiceCancel") }

    public static func putRole(_ role: NamedRole) -> Command { bots("putRole", ["named": Value(of: role)]) }

    public static func removeRole(_ id: String) -> Command { bots("removeRole", ["id": .text(id)]) }
}

extension Questions {
    public static func trust(_ agentId: String) -> Question<Trust> {
        Question("trust:\(agentId)", field: "trust") { _ in .trust(agentId) }
    }

    public static func payAlone(_ agentId: String) -> Question<PayAlone> {
        Question("payAlone:\(agentId)", field: "payAlone") { _ in .payAlone(agentId) }
    }

    public static func botPeople(_ agentId: String) -> Question<BotPeople> {
        Question("botPeople:\(agentId)", field: "botPeople") { _ in .botPeople(agentId) }
    }

    public static func deeds(_ agentId: String) -> Question<[BotDeed]> {
        Question("deeds:\(agentId)", field: "deeds") { _ in .deeds(agentId) }
    }

    public static func madeBy(_ agentId: String) -> Question<[Made]> {
        Question("madeBy:\(agentId)", field: "made") { _ in .madeBy(agentId) }
    }

    /// The settings of the server, of which the page of a bot reads the apps that are linked.
    public static var serverSettings: Question<ServerSettings> {
        Question("settings", field: "settings") { _ in .settings() }
    }

    public static var voice: Question<VoiceStatus> {
        Question("voice", field: "voice") { _ in .voice() }
    }
}
