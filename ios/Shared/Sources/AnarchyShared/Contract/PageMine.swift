// What the screens of the settings that are the person's own ask and are told: being away, their rules, what
// goes without asking, how long a request waits, old conversations and the other app that is told of what
// ends. As web/src/lib/protocol.ts, with only what the app shows.
import Foundation

/// Every command of these screens.
let mineCommandsSent = [
    "away", "goAway", "comeBack", "rules", "addRule", "removeRule", "standing", "takeBack", "requestWaits",
    "setRequestWaits", "leaving", "leaveOld", "keepOld", "ownData", "setAudioDays", "tell", "putTell",
    "removeTell", "sendTellAgain", "testNotices",
]

/// Somebody away: until when, and who was asked to answer for them.
public struct StandIn: Codable, Sendable, Equatable {
    public var delegate: String?
    @Lenient public var accepted: Bool = false
    @Lenient public var until: Int64 = 0
}

/// `mine` is also there once over, until the person has seen what was answered for them.
public struct StandIns: Codable, Sendable, Equatable {
    public var mine: StandIn?
    /// Who could be asked to answer for the person.
    @Lenient public var helpers: [String] = []
}

public struct Rule: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    @Lenient public var text: String = ""
}

/// One thing that goes without asking: which of the other fields it has is said by `kind`.
public struct Leave: Codable, Sendable, Equatable, Identifiable {
    public var key: String
    public var agentId: String
    public var kind: String
    public var since: Int64?
    public var uses: Int?
    @Lenient public var what: String = ""
    @Lenient public var area: String = ""
    @Lenient public var name: String = ""
    @Lenient public var tool: String = ""
    @Lenient public var site: String = ""
    @Lenient public var eachLimit: Int64 = 0
    @Lenient public var dayLimit: Int64 = 0
    @Lenient public var currency: String = ""

    public var id: String { key }
}

public struct StandingLeaves: Codable, Sendable, Equatable {
    @Lenient public var leaves: [Leave] = []
}

/// How long a request waits, in milliseconds, and whether one that waits long goes by e-mail.
public struct RequestWaits: Codable, Sendable, Equatable {
    public var lasts: Int64
    @Lenient public var mail: Bool = false
    @Lenient public var mailAccount: Bool = false
}

public struct LeavingChat: Codable, Sendable, Equatable, Identifiable {
    public var conversationId: String
    @Lenient public var title: String = ""
    @Lenient public var on: Int64 = 0

    public var id: String { conversationId }
}

/// Without `months` nothing leaves by itself.
public struct OldChats: Codable, Sendable, Equatable {
    public var months: Int?
    @Lenient public var conversations: [LeavingChat] = []
}

public struct OwnData: Codable, Sendable, Equatable {
    public var audioDays: Int?
}

/// Where the other app is and of what it is told.
public struct TellingTo: Codable, Sendable, Equatable {
    public var host: String
    @Lenient public var routines: Bool = false
    @Lenient public var flows: Bool = false
    @Lenient public var requests: Bool = false
}

public struct TellCall: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    public var kind: String
    @Lenient public var name: String = ""
    @Lenient public var result: String = ""
    @Lenient public var at: Int64 = 0
    @Lenient public var state: String = ""
}

/// `key` signs the calls, and comes only the one time it is made.
public struct Tell: Codable, Sendable, Equatable {
    public var telling: TellingTo?
    @Lenient public var calls: [TellCall] = []
    public var key: String?
}

/// Where a notice tried arrived and, where not, why.
public struct Trial: Codable, Sendable, Equatable {
    public var way: String
    @Lenient public var here: Bool = false
    public var why: String?
}

extension Command {
    private static func mine(_ type: String, _ fields: [String: Value?] = [:]) -> Command {
        Command(type: type, fields: fields.compactMapValues { $0 })
    }

    public static func away() -> Command { mine("away") }

    public static func goAway(until: Int64, delegate: String?, routines: Bool) -> Command {
        mine(
            "goAway",
            ["until": .number(until), "delegate": delegate.map(Value.text), "routines": .flag(routines)])
    }

    public static func comeBack() -> Command { mine("comeBack") }
    public static func rules() -> Command { mine("rules") }
    public static func addRule(_ text: String) -> Command { mine("addRule", ["text": .text(text)]) }
    public static func removeRule(_ id: String) -> Command { mine("removeRule", ["id": .text(id)]) }
    public static func standing() -> Command { mine("standing") }
    /// Without a key, all of them.
    public static func takeBack(_ key: String?) -> Command { mine("takeBack", ["key": key.map(Value.text)]) }
    public static func requestWaits() -> Command { mine("requestWaits") }

    public static func setRequestWaits(lasts: Int64, mail: Bool) -> Command {
        mine("setRequestWaits", ["lasts": .number(lasts), "mail": .flag(mail)])
    }

    public static func leaving() -> Command { mine("leaving") }

    /// Without months nothing leaves.
    public static func leaveOld(_ months: Int?) -> Command {
        mine("leaveOld", ["months": months.map { .number(Int64($0)) }])
    }

    public static func keepOld(_ conversationId: String) -> Command {
        mine("keepOld", ["conversationId": .text(conversationId)])
    }

    public static func ownData() -> Command { mine("ownData") }

    /// Without days every recording is kept.
    public static func setAudioDays(_ days: Int?) -> Command {
        mine("setAudioDays", ["days": days.map { .number(Int64($0)) }])
    }

    /// A notice to try the channels with: the answer says where it arrived and, where not, why.
    public static func testNotices(language: String) -> Command {
        mine("testNotices", ["language": .text(tongue(of: language))])
    }

    public static func tell() -> Command { mine("tell") }

    /// Without a link the one there is stays.
    public static func putTell(link: String?, routines: Bool, flows: Bool, requests: Bool, newKey: Bool) -> Command {
        mine(
            "putTell",
            [
                "link": link.map(Value.text), "routines": .flag(routines), "flows": .flag(flows),
                "requests": .flag(requests), "newKey": .flag(newKey),
            ])
    }

    public static func removeTell() -> Command { mine("removeTell") }
    public static func sendTellAgain(_ id: String) -> Command { mine("sendTellAgain", ["id": .text(id)]) }
}
