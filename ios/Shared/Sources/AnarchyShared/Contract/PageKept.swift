// What the screens of "Seus dados" ask and are told: the passwords of sites, the card, the personal data, the
// certificates, the keys and the folder of notes. As web/src/lib/protocol.ts, with only what the app shows.
// What is typed here goes to the server and is kept nowhere on the phone.
import Foundation

/// Every command of these screens.
let keptCommandsSent = [
    "keptForPages", "putSitePassword", "removeSitePassword", "putCertificate", "removeCertificate",
    "importSitePasswords", "putCard", "removeCard", "setCardCeilings", "setHiddenWord", "putPersonalData",
    "putSecret", "removeSecret", "notesFolder", "setNotesFolder",
]

public struct PasswordUse: Codable, Sendable, Equatable {
    @Lenient public var at: Int64 = 0
    public var bot: String?
    public var conversation: String?
}

public struct SavedSite: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    @Lenient public var site: String = ""
    @Lenient public var user: String = ""
    @Lenient public var agentIds: [String] = []
    @Lenient public var hasKey: Bool = false
    @Lenient public var byMail: Bool = false
    @Lenient public var askEach: Bool = false
    public var used: PasswordUse?
}

/// A card kept is never shown again: only whose it is, until when and how it ends. Ceilings are in cents.
public struct SavedCard: Codable, Sendable, Equatable {
    public var currency: String
    public var eachLimit: Int64?
    public var dayLimit: Int64?
    public var holder: String
    public var expiry: String
    public var tail: String

    public init(
        currency: String, eachLimit: Int64? = nil, dayLimit: Int64? = nil, holder: String, expiry: String,
        tail: String
    ) {
        self.currency = currency
        self.eachLimit = eachLimit
        self.dayLimit = dayLimit
        self.holder = holder
        self.expiry = expiry
        self.tail = tail
    }
}

public struct PersonalDetails: Codable, Sendable, Equatable {
    @Lenient public var name: String = ""
    @Lenient public var phone: String = ""
    @Lenient public var email: String = ""
    @Lenient public var street: String = ""
    @Lenient public var city: String = ""
    @Lenient public var region: String = ""
    @Lenient public var postcode: String = ""

    public init() {}

    var value: Value {
        .object([
            "name": .text(name), "phone": .text(phone), "email": .text(email), "street": .text(street),
            "city": .text(city), "region": .text(region), "postcode": .text(postcode),
        ])
    }
}

public struct CertificateUse: Codable, Sendable, Equatable {
    @Lenient public var at: Int64 = 0
    @Lenient public var site: String = ""
}

public struct SavedCertificate: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    @Lenient public var name: String = ""
    @Lenient public var holder: String = ""
    @Lenient public var number: String = ""
    @Lenient public var until: Int64 = 0
    @Lenient public var agentIds: [String] = []
    public var used: CertificateUse?
}

public struct KeptForBots: Codable, Sendable, Equatable {
    @Lenient public var sites: [SavedSite] = []
    public var card: SavedCard?
    public var details: PersonalDetails
    @Lenient public var hidden: [String] = []
    @Lenient public var certificates: [SavedCertificate] = []
    public var certificateProblem: String?
}

/// A key kept: only how it ends is ever said again.
public struct VaultSecret: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    @Lenient public var name: String = ""
    @Lenient public var end: String = ""
    @Lenient public var agentIds: [String] = []
}

public struct NotesShelf: Codable, Sendable, Equatable {
    public var folder: String?
    @Lenient public var readable: Bool = false
    @Lenient public var notes: Int = 0
    /// Folders of notes found on the server, to be chosen with no typing.
    @Lenient public var found: [String] = []
}

/// A password read from the file a browser exports.
public struct BroughtPassword: Sendable, Hashable {
    public var site: String
    public var user: String
    public var password: String
}

/// A password as it is written on the screen.
public struct SiteEntry: Sendable {
    public var id: String
    public var site: String
    public var user: String
    public var password: String
    public var agentIds: [String]
    public var byMail: Bool
    public var askEach: Bool

    public init(
        id: String, site: String, user: String, password: String, agentIds: [String], byMail: Bool = false,
        askEach: Bool = false
    ) {
        self.id = id
        self.site = site
        self.user = user
        self.password = password
        self.agentIds = agentIds
        self.byMail = byMail
        self.askEach = askEach
    }
}

extension Command {
    private static func keeping(_ type: String, _ fields: [String: Value?] = [:]) -> Command {
        Command(type: type, fields: fields.compactMapValues { $0 })
    }

    private static func written(_ text: String?) -> Value? {
        guard let text, !text.isEmpty else { return nil }
        return .text(text)
    }

    private static func ids(_ ids: [String]) -> Value { .list(ids.map(Value.text)) }

    public static func keptForPages() -> Command { keeping("keptForPages") }

    /// Without a password the one kept stays; `codeKey` is as `codeKeySent` says it.
    public static func putSitePassword(_ entry: SiteEntry, codeKey: String?) -> Command {
        keeping(
            "putSitePassword",
            [
                "id": .text(entry.id), "site": .text(entry.site), "user": .text(entry.user),
                "password": written(entry.password), "agentIds": ids(entry.agentIds),
                "codeKey": codeKey.map(Value.text), "byMail": .flag(entry.byMail), "askEach": .flag(entry.askEach),
            ])
    }

    public static func removeSitePassword(_ id: String) -> Command {
        keeping("removeSitePassword", ["id": .text(id)])
    }

    /// Without a file only who may use it changes.
    public static func putCertificate(id: String, file: Data?, password: String, agentIds: [String]) -> Command {
        keeping(
            "putCertificate",
            [
                "id": .text(id), "file": file.map { .text($0.base64EncodedString()) },
                "password": file == nil ? nil : .text(password), "agentIds": ids(agentIds),
            ])
    }

    public static func removeCertificate(_ id: String) -> Command {
        keeping("removeCertificate", ["id": .text(id)])
    }

    public static func importSitePasswords(_ chosen: [BroughtPassword]) -> Command {
        let entries = chosen.map { one -> Value in
            .object(["site": .text(one.site), "user": .text(one.user), "password": .text(one.password)])
        }
        return keeping("importSitePasswords", ["entries": .list(entries)])
    }

    public static func putCard(number: String, holder: String, expiry: String) -> Command {
        keeping("putCard", ["number": .text(number), "holder": .text(holder), "expiry": .text(expiry)])
    }

    public static func removeCard() -> Command { keeping("removeCard") }

    /// Without an amount there is no ceiling.
    public static func setCardCeilings(currency: String, eachLimit: Int64?, dayLimit: Int64?) -> Command {
        keeping(
            "setCardCeilings",
            [
                "currency": .text(currency), "eachLimit": eachLimit.map(Value.number),
                "dayLimit": dayLimit.map(Value.number),
            ])
    }

    public static func setHiddenWord(_ word: String, hide: Bool) -> Command {
        keeping("setHiddenWord", ["word": .text(word), "hide": .flag(hide)])
    }

    public static func putPersonalData(_ data: PersonalDetails) -> Command {
        keeping("putPersonalData", ["data": data.value])
    }

    /// Without a value the one kept stays.
    public static func putSecret(id: String, name: String, value: String, agentIds: [String]) -> Command {
        keeping(
            "putSecret",
            ["id": .text(id), "name": .text(name), "value": written(value), "agentIds": ids(agentIds)])
    }

    public static func removeSecret(_ id: String) -> Command { keeping("removeSecret", ["id": .text(id)]) }
    public static func notesFolder() -> Command { keeping("notesFolder") }

    /// Without a folder none is read.
    public static func setNotesFolder(_ folder: String?) -> Command {
        keeping("setNotesFolder", ["folder": folder.map(Value.text)])
    }
}
