// From where this server is reached, the other servers of the person, the backup kept elsewhere and the answers
// people reported. As web/src/lib/protocol.ts, with only what the app shows.
import Foundation

/// Every command of these screens.
let reachCommandsSent = [
    "places", "accountServers", "keptServers", "keepServer", "forgetServer", "copies", "copyToServer",
    "showCopiesKey", "stopCopies", "stopTakingCopies", "answerReports", "closeAnswerReport",
]

/// This server once it is of an account.
public struct AccountReach: Codable, Sendable, Equatable {
    public var name: String?
    /// There is no certificate for the name yet.
    @Lenient public var preparing: Bool = false
    public var trouble: String?
    /// The e-mail of the account, with its middle left out.
    public var account: String?
    /// Someone may pretend to be this computer.
    @Lenient public var strange: Bool = false
}

public struct ReachPlaces: Codable, Sendable, Equatable {
    public var account: AccountReach?
}

/// A computer of the account, which is not this one.
public struct OtherServer: Codable, Sendable, Equatable, Identifiable {
    public var name: String
    @Lenient public var label: String = ""
    @Lenient public var address: String = ""
    @Lenient public var online: Bool = false
    @Lenient public var seenAt: Int64 = 0
    public var version: String?

    public var id: String { name }
}

public struct OtherServers: Codable, Sendable, Equatable {
    /// The account says which they are.
    @Lenient public var listed: Bool = false
    @Lenient public var servers: [OtherServer] = []
}

/// A server the person goes to, by the name given to it.
public struct NamedServer: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    @Lenient public var name: String = ""
    @Lenient public var address: String = ""

    public init(id: String, name: String, address: String) {
        self.id = id
        self.name = name
        self.address = address
    }
}

/// The one of these that is at the address one is on.
public func hereAmong(_ kept: [NamedServer], origin: String) -> NamedServer? {
    kept.first { $0.address == origin || $0.address == "\(origin)/" }
}

/// The backup kept on another computer.
public struct OutsideCopies: Codable, Sendable, Equatable {
    @Lenient public var sends: Bool = false
    /// `server` of the account, or `bucket` of a service of storage.
    @Lenient public var kind: String = ""
    public var sentAt: Int64?
    public var sentBytes: Int64?
    @Lenient public var failed: Bool = false
    /// Copies of another server are taken here.
    @Lenient public var takes: Bool = false
    @Lenient public var server: String = ""
    @Lenient public var keeps: String = ""
}

/// The one time a key is shown.
public struct ShownKey: Codable, Sendable, Equatable {
    public var key: String
}

public struct ReportedAnswer: Codable, Sendable, Equatable, Identifiable {
    public var id: Int64
    @Lenient public var at: Int64 = 0
    @Lenient public var by: String = ""
    @Lenient public var bot: String = ""
    @Lenient public var text: String = ""
    @Lenient public var reason: String = ""
    @Lenient public var note: String = ""
}

extension Command {
    private static func reach(_ type: String, _ fields: [String: Value?] = [:]) -> Command {
        Command(type: type, fields: fields.compactMapValues { $0 })
    }

    public static func places() -> Command { reach("places") }
    public static func accountServers() -> Command { reach("accountServers") }
    public static func keptServers() -> Command { reach("keptServers") }

    public static func keepServer(_ server: NamedServer) -> Command {
        reach(
            "keepServer",
            ["id": .text(server.id), "name": .text(server.name), "address": .text(server.address)])
    }

    public static func forgetServer(_ id: String) -> Command { reach("forgetServer", ["id": .text(id)]) }

    /// `confirmed` when the person says that a server that changed is still theirs.
    public static func copyToServer(_ server: String, confirmed: Bool) -> Command {
        reach("copyToServer", ["server": .text(server), "confirmed": confirmed ? .flag(true) : nil])
    }

    /// The key of the copies sent, or of the ones kept here for another server.
    public static func showCopiesKey(kept: Bool) -> Command { reach("showCopiesKey", ["kept": .flag(kept)]) }
    public static func stopCopies() -> Command { reach("stopCopies") }
    public static func stopTakingCopies() -> Command { reach("stopTakingCopies") }
    public static func answerReports() -> Command { reach("answerReports") }
    public static func closeAnswerReport(_ id: Int64) -> Command { reach("closeAnswerReport", ["id": .number(id)]) }
}
