// What the store and the linking of services say and ask. The source is web/src/lib/protocol.ts and
// crates/server/src/wire.rs.
import Foundation

/// A service the program knows, from its table or from a list of the releases.
public struct ListedService: Codable, Sendable, Equatable, Identifiable {
    public var key: String
    @Lenient public var name: String = ""
    @Lenient public var address: String = ""
    /// `browser`, `open`, `key`, `parts`, `app`, `chat`, `vault` or `local`.
    @Lenient public var enters: String = "browser"
    public var registration: String?
    /// The service this one is a part of, which is the only one listed.
    public var part: String?
    @Lenient public var middle: Bool = false
    @Lenient public var subject: String = ""
    @Lenient public var site: String = ""
    public var privacy: String?
    @Lenient public var money: Bool = false
    @Lenient public var brazil: Bool = false
    @Lenient public var dev: Bool = false
    /// Told only by a list: what it is for, two sentences about it and three things to ask for.
    public var words: [String: [String]]?

    public var id: String { key }
}

/// What a list of the releases changed in the services of the store.
public struct StoreList: Codable, Sendable, Equatable {
    @Lenient public var services: [ListedService] = []
    @Lenient public var down: [String] = []
    @Lenient public var gone: [String] = []
}

public struct BotLevel: Codable, Sendable, Equatable {
    public var agentId: String
    /// `reads`, `asks` or `does`. Without one, the bot does not use the service.
    public var level: String?
}

/// A linked app of the server, by the name the person gave it.
public struct Connector: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    @Lenient public var name: String = ""
    @Lenient public var address: String = ""
    public var on: Bool?
    public var tools: Int?
    /// `offline`, `refused`, `signIn` or `signInAgain`.
    public var error: String?
    /// Present when it is only looked at, by a key that was typed.
    public var byKey: Value?
    /// Its key in the store, when it came from there.
    public var service: String?
    /// `moved`, `down` or `unchecked`, against the list of the store.
    public var listing: String?
    /// The person's own account, not the house's.
    @Lenient public var mine: Bool = false
    /// The picture of its site is at `/connectors/{id}/icon`.
    @Lenient public var icon: Bool = false
    @Lenient public var bots: [BotLevel] = []
}

public struct Registration: Codable, Sendable, Equatable {
    public var provider: String
}

public struct GoogleAccount: Codable, Sendable, Equatable {
    @Lenient public var name: String = ""
    @Lenient public var signedIn: Bool = false
}

public struct GoogleApps: Codable, Sendable, Equatable, Absent {
    public var account: String?
    @Lenient public var mail: [GoogleAccount] = []
    @Lenient public var calendar: [GoogleAccount] = []

    public static var absent: GoogleApps { GoogleApps() }
}

public struct ChatBot: Codable, Sendable, Equatable {
    public var error: String?
}

public struct ChatNotices: Codable, Sendable, Equatable, Absent {
    public var discordBot: ChatBot?

    public static var absent: ChatNotices { ChatNotices() }
}

/// What the store reads of the reply to `settings`; the rest of it is of the pages of Configurações.
public struct StoreSettings: Codable, Sendable, Equatable {
    @Lenient public var connectors: [Connector] = []
    public var store: StoreList?
    @Lenient public var registrations: [Registration] = []
    @Lenient public var google: GoogleApps = GoogleApps()
    @Lenient public var notices: ChatNotices = ChatNotices()
}

/// What linking a service came to: `ready`, `visit` (a page to sign in at), `unwelcome` or `atTheComputer`.
public struct LinkedNext: Codable, Sendable, Equatable {
    public var state: String
    @Lenient public var path: String = ""
}

/// A service a bot offers under its answer.
public struct ServiceOffer: Codable, Sendable, Equatable {
    public var messageId: String
    public var service: String
}

/// What a bot offered ready may reach.
public struct Reach: Codable, Sendable, Equatable {
    @Lenient public var web: Bool = false
    @Lenient public var files: Bool = false
    @Lenient public var calendar: Bool = false
    @Lenient public var mail: Bool = false
    @Lenient public var shape: String = ""
    @Lenient public var color: String = ""
}

public struct ReadyBot: Codable, Sendable, Equatable, Identifiable {
    public var key: String
    /// Only those shown in the store have it.
    public var shelf: Reach?

    public var id: String { key }
}

/// A bot of a file, as the server read it, before it is accepted.
public struct ReadBot: Codable, Sendable, Equatable {
    @Lenient public var name: String = ""
    @Lenient public var role: String = ""
    @Lenient public var way: String = ""
    @Lenient public var shape: String = ""
    @Lenient public var color: String = ""
}

public struct BotsRead: Codable, Sendable, Equatable {
    @Lenient public var bots: [ReadBot] = []
    public var problem: String?
}

let storeCommandsSent = [
    "linkService", "finishSignIn", "askAtTheComputer", "setServiceLevels", "unlinkService", "answerServiceOffer",
    "readyBots", "putSkill", "readBots", "acceptBots", "arrange", "startMenu",
]

private func store(_ type: String, _ fields: [String: Value] = [:]) -> Command {
    Command(type: type, fields: fields)
}

extension Command {
    static func linkService(_ key: String, house: Bool) -> Command {
        store("linkService", house ? ["service": .text(key), "house": true] : ["service": .text(key)])
    }

    /// Finishes with the address the browser came back to.
    static func finishSignIn(_ address: String) -> Command {
        store("finishSignIn", ["address": .text(address)])
    }

    /// A notice to who asks, to link `name` at the computer of the server.
    public static func askAtTheComputer(_ name: String) -> Command {
        store("askAtTheComputer", ["name": .text(name)])
    }

    public static func setServiceLevels(_ id: String, _ levels: [BotLevel]) -> Command {
        store("setServiceLevels", ["id": .text(id), "levels": Value(of: levels)])
    }

    public static func unlinkService(_ id: String) -> Command {
        store("unlinkService", ["id": .text(id)])
    }

    public static func answerServiceOffer(_ conversationId: String, messageId: String, link: Bool) -> Command {
        store(
            "answerServiceOffer",
            ["conversationId": .text(conversationId), "messageId": .text(messageId), "link": .flag(link)])
    }

    static func readyBots() -> Command {
        store("readyBots")
    }

    /// A skill of the store, for the bots chosen.
    public static func putSkill(
        _ id: String, name: String, about: String, text: String, icon: String, color: String, agentIds: [String]
    ) -> Command {
        let skill: [String: Value] = [
            "id": .text(id), "name": .text(name), "about": .text(about), "text": .text(text), "icon": .text(icon),
            "color": .text(color), "version": .number(0), "agentIds": .list(agentIds.map(Value.text)),
        ]
        return store("putSkill", ["skill": .object(skill)])
    }

    private static func sources(_ file: String) -> Value {
        .list([.object(["path": "bot.json", "text": .text(file)])])
    }

    /// What a file of one bot brings, before anything is kept.
    public static func readBot(_ file: String) -> Command {
        store("readBots", ["files": sources(file)])
    }

    /// Brings the one bot of the file, which gets `agentId`.
    public static func acceptBot(_ file: String, agentId: String) -> Command {
        store("acceptBots", ["files": sources(file), "chosen": .list([.number(0)]), "agentId": .text(agentId)])
    }

    public static func arrangeApp(_ key: String, pinned: Bool, before: String?) -> Command {
        var fields: [String: Value] = ["kind": "app", "id": .text(key), "pinned": .flag(pinned)]
        if let before { fields["before"] = .text(before) }
        return store("arrange", fields)
    }

    public static func startMenu(_ keys: [String]) -> Command {
        store("startMenu", ["keys": .list(keys.map(Value.text))])
    }
}
