// What the settings ask of the server. As web/src/lib/protocol.ts, with only what the app shows.
import Foundation

/// The providers of AI by the name people know each by.
public let engineNames = ["claude": "Claude", "codex": "Codex"]

/// Every command of the settings.
let settingsCommandsSent = [
    "settings", "myYear", "noticeChoices", "setNoticeChoice", "setNotices", "quiet", "way", "offering",
    "voiceRemove", "setMode",
]

public struct NoticeKinds: Codable, Sendable, Equatable {
    public var requests: Bool
    public var answers: Bool
    public var routines: Bool
    public var limit: Bool
    public var reminders: Bool

    public init(requests: Bool, answers: Bool, routines: Bool, limit: Bool, reminders: Bool) {
        self.requests = requests
        self.answers = answers
        self.routines = routines
        self.limit = limit
        self.reminders = reminders
    }
}

/// One level of notices for every channel at once.
public enum NoticeLevel: String, Sendable, CaseIterable {
    case all, mine, none

    public var kinds: NoticeKinds {
        switch self {
        case .all: NoticeKinds(requests: true, answers: true, routines: true, limit: true, reminders: true)
        case .mine: NoticeKinds(requests: true, answers: false, routines: false, limit: false, reminders: true)
        case .none: NoticeKinds(requests: false, answers: false, routines: false, limit: false, reminders: false)
        }
    }
}

/// The level the browsers and each connected chat are told; nothing when they differ or it is none of them.
public func levelOf(push: NoticeKinds, chats: [NoticeKinds]) -> NoticeLevel? {
    NoticeLevel.allCases.first { level in ([push] + chats).allSatisfy { $0 == level.kinds } }
}

public struct Tied: Codable, Sendable, Equatable {
    @Lenient public var tied: Bool = false
    public var error: String?
    /// The name of the bot, or the number of WhatsApp.
    @Lenient public var name: String = ""
    @Lenient public var number: String = ""
    /// Carried by the link of Telegram while it is tied to nobody, and written in the chat of WhatsApp.
    public var code: String?
    /// Of Telegram: a link that opens the chat with the code typed.
    public var phone: ChatOpening?
    /// Of Slack and of Discord, while the chat is to be tied.
    public var open: String?
    public var wait: ChatWaiting?
    public var setup: NumberSetup?
}

public struct ServerNotices: Codable, Sendable, Equatable {
    public var push: NoticeKinds
    public var telegram: NoticeKinds
    public var whatsapp: NoticeKinds
    public var slack: NoticeKinds
    public var discord: NoticeKinds
    public var bot: Tied?
    public var number: Tied?
    public var slackBot: Tied?
    public var discordBot: Tied?
    public var link: TelegramOffer?

    /// The channels there are: the browsers, and each chat that is connected.
    public var ways: [(way: String, kinds: NoticeKinds)] {
        let chats: [(String, Tied?, NoticeKinds)] = [
            ("telegram", bot, telegram), ("whatsapp", number, whatsapp), ("slack", slackBot, slack),
            ("discord", discordBot, discord),
        ]
        return [("push", push)] + chats.filter { $0.1 != nil }.map { ($0.0, $0.2) }
    }

    public var level: NoticeLevel? { levelOf(push: push, chats: ways.dropFirst().map(\.kinds)) }

    /// The chat of a channel, where the server has one.
    public func chat(of way: String) -> Tied? {
        switch way {
        case "telegram": bot
        case "whatsapp": number
        case "slack": slackBot
        case "discord": discordBot
        default: nil
        }
    }
}

/// How one of the programs that run the models stands. `broken`: it is there and does not open.
public struct ServerEngine: Codable, Sendable, Equatable {
    public var engine: String
    public var account: Value?
    @Lenient public var installed: Bool = false
    public var version: String?
    @Lenient public var broken: Bool = false

    public init(engine: String, installed: Bool = false, broken: Bool = false) {
        self.engine = engine
        self.installed = installed
        self.broken = broken
    }
}

public struct ServerBackup: Codable, Sendable, Equatable {
    public var at: Int64?
    @Lenient public var failed: Bool = false
    @Lenient public var copies: [KeptBackup] = []
}

/// What of the settings of the server the app says.
public struct LinkedApp: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    @Lenient public var name: String = ""
}

public struct ServerSettings: Codable, Sendable, Equatable {
    @Lenient public var connectors: [LinkedApp] = []
    @Lenient public var engines: [ServerEngine] = []
    @Lenient public var secrets: [VaultSecret] = []
    @Lenient public var sessions: [Device] = []
    @Lenient public var accounts: [ProviderAccount] = []
    public var notices: ServerNotices?
    public var backup: ServerBackup?
    public var limitUsd: Double?
    public var keptPercent: Int?
    public var spare: SpareModel?
    public var spareAt: Int?
    public var dayLimitUsd: Double?
    public var terminal: TerminalState?
    /// Whether an answer with a link shows what is behind it.
    @Lenient public var linkCards: Bool = false
}

public struct YearBot: Codable, Sendable, Equatable {
    public var agentId: String
    @Lenient public var requests: Int = 0
    @Lenient public var spentUsd: Double = 0

    public init(agentId: String, requests: Int, spentUsd: Double) {
        self.agentId = agentId
        self.requests = requests
        self.spentUsd = spentUsd
    }
}

public struct MyYear: Codable, Sendable, Equatable {
    public var year: Int
    /// The requests of each day, from the first of January.
    @Lenient public var days: [Int] = []
    @Lenient public var streak: Int = 0
    /// Whether there ever was a request.
    @Lenient public var ever: Bool = false
    @Lenient public var bots: [YearBot] = []
}

public struct NoticeChoice: Codable, Sendable, Equatable, Identifiable {
    public var agentId: String
    /// `all`, `waiting` or `nothing`.
    public var about: String

    public var id: String { agentId }
}

/// The hours in which the bots wait with what they have to say. No day at all is none.
public struct Quiet: Codable, Sendable, Equatable {
    public var from: String
    public var to: String
    public var zone: String
    public var days: [Int]

    public init(from: String, to: String, zone: String, days: [Int]) {
        self.from = from
        self.to = to
        self.zone = zone
        self.days = days
    }
}

public struct Offering: Codable, Sendable, Equatable {
    public var on: Bool
    /// `calm`, `normal` or `active`.
    public var reach: String
    public var topics: [String]?
    public var halved: Bool?

    /// How many a day each choice lets through, as the server counts them.
    public var times: Int { reach == "calm" ? 1 : reach == "active" ? 6 : 3 }
}

public enum Chime: String, Codable, Sendable, CaseIterable {
    case bell, drop, ring
}

/// The way this person has the program, as far as the app shows it.
public struct OwnWay: Codable, Sendable, Equatable {
    public var sounds: Bool?
    public var sound: String?

    public init(sounds: Bool? = nil, sound: String? = nil) {
        self.sounds = sounds
        self.sound = sound
    }

    /// What is heard when a bot finishes, nothing when no sound is.
    public var chime: Chime? {
        sounds == true ? sound.flatMap(Chime.init(rawValue:)) ?? .bell : nil
    }
}

extension Command {
    private static func setting(_ type: String, _ fields: [String: Value] = [:]) -> Command {
        Command(type: type, fields: fields)
    }

    public static func settings() -> Command { setting("settings") }

    public static func removeVoice() -> Command { setting("voiceRemove") }
    public static func setMode(advanced: Bool) -> Command { setting("setMode", ["advanced": .flag(advanced)]) }

    /// `offset` is how far the clock here is ahead of UTC, in minutes.
    public static func myYear(offset: Int) -> Command { setting("myYear", ["offset": .number(Int64(offset))]) }

    public static func noticeChoices() -> Command { setting("noticeChoices") }

    public static func setNoticeChoice(_ agentId: String, about: String, exception: Bool) -> Command {
        setting("setNoticeChoice", ["agentId": .text(agentId), "about": .text(about), "exception": .flag(exception)])
    }

    public static func setNotices(way: String, kinds: NoticeKinds) -> Command {
        setting("setNotices", ["way": .text(way), "kinds": Value(of: kinds)])
    }

    public static func quiet(set: Quiet? = nil) -> Command {
        setting("quiet", set.map { ["set": Value(of: $0)] } ?? [:])
    }

    public static func way(sound: Chime?) -> Command {
        var set: [String: Value] = ["sounds": .flag(sound != nil)]
        if let sound { set["sound"] = .text(sound.rawValue) }
        return setting("way", ["set": .object(set)])
    }

    public static func offering(set: Offering? = nil) -> Command {
        setting("offering", set.map { ["set": Value(of: $0)] } ?? [:])
    }
}
