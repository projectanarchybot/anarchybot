// What ties the chats of a person to their notices, and what they write about themselves. As
// web/src/lib/protocol.ts, with only what the app shows.
import Foundation

/// Every command of these screens.
let tiesCommandsSent = [
    "linkTelegram", "disconnectTelegram", "newTelegramCode", "newWhatsappCode", "disconnectWhatsapp", "untieChat",
    "retryWhatsapp", "awaitChat", "pickChatNumber", "endChatWait", "setMe",
]

/// A link that a phone opens.
public struct ChatOpening: Codable, Sendable, Equatable {
    public var open: String
}

/// How the wait for a chat of Slack or of Discord stands: the numbers to tap, once somebody wrote to it.
public struct ChatWaiting: Codable, Sendable, Equatable {
    @Lenient public var numbers: [Int] = []
    public var failed: String?
}

/// How far the server got in setting a number of WhatsApp up.
public struct NumberSetup: Codable, Sendable, Equatable {
    public var state: String
    public var problem: String?
    public var permission: String?
}

/// Linking Telegram by one touch, while there is no bot: `phone` holds while the link does.
public struct TelegramOffer: Codable, Sendable, Equatable {
    public var phone: ChatOpening?
    public var failed: String?
}

/// WhatsApp takes the number as digits alone.
public func whatsappOpens(number: String, code: String) -> String {
    let digits = number.filter { $0.isASCII && $0.isNumber }
    let text = code.addingPercentEncoding(withAllowedCharacters: .alphanumerics) ?? ""
    return "https://wa.me/\(digits)?text=\(text)"
}

/// What a person writes about themselves. Without a photo the one kept stays, unless `dropPhoto`.
public struct NewMe: Sendable {
    public var name: String
    public var callsMe: String
    public var color: String?
    public var photo: Data?
    public var dropPhoto: Bool
    public var hidesReading: Bool

    public init(
        name: String, callsMe: String, color: String?, photo: Data? = nil, dropPhoto: Bool = false,
        hidesReading: Bool
    ) {
        self.name = name
        self.callsMe = callsMe
        self.color = color
        self.photo = photo
        self.dropPhoto = dropPhoto
        self.hidesReading = hidesReading
    }
}

extension Command {
    private static func tie(_ type: String, _ fields: [String: Value?] = [:]) -> Command {
        Command(type: type, fields: fields.compactMapValues { $0 })
    }

    public static func linkTelegram(language: String) -> Command {
        tie("linkTelegram", ["language": .text(tongue(of: language))])
    }

    public static func disconnectTelegram() -> Command { tie("disconnectTelegram") }
    public static func disconnectWhatsapp() -> Command { tie("disconnectWhatsapp") }
    public static func retryWhatsapp() -> Command { tie("retryWhatsapp") }

    /// A new link to tie the chat of Telegram or of WhatsApp.
    public static func newChatCode(_ way: String) -> Command {
        tie(way == "telegram" ? "newTelegramCode" : "newWhatsappCode")
    }

    public static func untieChat(_ way: String) -> Command { tie("untieChat", ["way": .text(way)]) }
    public static func awaitChat(_ way: String) -> Command { tie("awaitChat", ["way": .text(way)]) }
    public static func endChatWait(_ way: String) -> Command { tie("endChatWait", ["way": .text(way)]) }

    public static func pickChatNumber(_ way: String, _ number: Int) -> Command {
        tie("pickChatNumber", ["way": .text(way), "number": .number(Int64(number))])
    }

    public static func setMe(_ me: NewMe) -> Command {
        tie(
            "setMe",
            [
                "name": .text(me.name), "callsMe": .text(me.callsMe), "color": me.color.map(Value.text),
                "photo": me.photo.map { .text($0.base64EncodedString()) }, "dropPhoto": .flag(me.dropPhoto),
                "hidesReading": .flag(me.hidesReading),
            ])
    }
}
