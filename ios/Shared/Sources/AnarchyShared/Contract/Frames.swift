// A frame from the server, told apart by its `type`.
import Foundation

/// What the server says of itself as the connection opens.
public struct Greeting: Sendable, Equatable {
    /// The contract it speaks and the oldest one of an app it takes.
    public var contract: Int
    public var least: Int
    public var version: String?
    /// What the person calls its computer, when they gave it a name.
    public var name: String?
}

public enum Frame: Sendable, Equatable {
    case welcome(run: String, me: Me?, server: Greeting)
    case reply(Reply)
    /// This device is to look otherwise: `theme` or `language` and its value.
    case look(setting: String, value: String)
    case teams(Workspace)
    case call(CallNews)
    /// How the calls of whoever this is stand.
    case phone(Phone)
    /// The order of this person, the apps of their menu and the way they have the program: said as the app
    /// connects and when they change.
    case arranged(Arrangement)
    /// The background of the menu of whoever this is: said as the app connects and when it changes.
    case background(Background)
    /// What changes inside one conversation. `seq` is where the next connection goes on from.
    case change(seq: Int64?, conversationId: String, event: Event)
}

public struct Reply: Sendable, Equatable {
    public var request: Int64
    public var error: String?
    public var reason: String
    let body: Data

    /// What the reply carries under this name, when it does and it can be read.
    func read<Value: Decodable>(_: Value.Type, at name: String) -> Value? {
        try? field(body, name)
    }
}

public enum Event: Sendable, Equatable {
    case whole(Conversation)
    case team([String])
    case title(String)
    case removed
    case gone(messageId: String)
    case said(Message)
    case text(messageId: String, text: String)
    case stepped(messageId: String, step: Step)
    case asks(messageId: String, approval: Approval)
    case closed(messageId: String, next: String?)
    case marked(messageId: String, readBy: String?)
    case activities([Activity])
    case attachments([Attachment])
    /// Those waiting for one person, who alone is to see them.
    case serviceOffers([ServiceOffer], of: String)
    case calls([CallRecord])
    case meetings([Meeting])
    /// Something this app does not show. It still counts where the next connection goes on.
    case other
}

/// The names of the server events the app reads, which a test holds against `wire.rs`.
let eventsRead = [
    "welcome", "reply", "appearance", "workspace", "conversation", "team", "title", "removed", "gone", "message",
    "text",
    "step", "approval", "closed", "marked", "activities", "attachments", "call", "phone",
    "arranged", "background", "serviceOffers", "calls", "meetings",
]

private struct Head: Decodable {
    let type: String?
    let request: Int64?
    let seq: Int64?
    let conversationId: String?
}

private struct Name: CodingKey {
    let stringValue: String
    var intValue: Int? { nil }

    init(stringValue: String) {
        self.stringValue = stringValue
    }

    init?(intValue _: Int) {
        nil
    }
}

private let wanted = CodingUserInfoKey(rawValue: "field")

/// One field of an object, by a name known only when it is read.
private struct Field<Value: Decodable>: Decodable {
    let value: Value

    init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: Name.self)
        let name = wanted.flatMap { decoder.userInfo[$0] as? String } ?? ""
        value = try container.decode(Value.self, forKey: Name(stringValue: name))
    }
}

private func field<Value: Decodable>(_ data: Data, _ name: String) throws -> Value {
    let decoder = JSONDecoder()
    if let wanted {
        decoder.userInfo[wanted] = name
    }
    return try decoder.decode(Field<Value>.self, from: data).value
}

/// Nothing comes of a frame this app has no use for, or cannot read.
public func decodeFrame(_ data: Data) -> Frame? {
    guard let head = try? JSONDecoder().decode(Head.self, from: data), let type = head.type else { return nil }
    do {
        switch type {
        case "welcome":
            // A server that says no number is of before there were numbers, and speaks the first.
            let server = Greeting(
                contract: (try? field(data, "contract")) ?? 1, least: (try? field(data, "least")) ?? 1,
                version: try? field(data, "version"), name: try? field(data, "name"))
            return .welcome(run: try field(data, "run"), me: try? field(data, "me"), server: server)
        case "reply":
            guard let request = head.request else { return nil }
            let reason: String? = try? field(data, "reason")
            return .reply(
                Reply(request: request, error: try? field(data, "error"), reason: reason ?? "server", body: data))
        case "appearance":
            return .look(setting: try field(data, "setting"), value: try field(data, "value"))
        case "workspace":
            return .teams(try field(data, "workspace"))
        case "call":
            return .call(try JSONDecoder().decode(CallNews.self, from: data))
        case "phone":
            return .phone(try field(data, "phone"))
        case "arranged":
            return .arranged(try field(data, "order"))
        case "background":
            return .background(try field(data, "background"))
        case "conversation":
            let conversation: Conversation = try field(data, "conversation")
            return .change(seq: head.seq, conversationId: conversation.id, event: .whole(conversation))
        default:
            guard let conversationId = head.conversationId else { return nil }
            return .change(seq: head.seq, conversationId: conversationId, event: try event(type, data))
        }
    } catch {
        return nil
    }
}

private func event(_ type: String, _ data: Data) throws -> Event {
    func messageId() throws -> String { try field(data, "messageId") }
    switch type {
    case "team": return .team(try field(data, "agentIds"))
    case "title": return .title(try field(data, "title"))
    case "removed": return .removed
    case "gone": return .gone(messageId: try messageId())
    case "message": return .said(try field(data, "message"))
    case "text": return .text(messageId: try messageId(), text: try field(data, "text"))
    case "step": return .stepped(messageId: try messageId(), step: try field(data, "step"))
    case "approval": return .asks(messageId: try messageId(), approval: try field(data, "approval"))
    case "closed": return .closed(messageId: try messageId(), next: try? field(data, "next"))
    case "marked": return .marked(messageId: try messageId(), readBy: try? field(data, "readBy"))
    case "activities": return .activities(try field(data, "activities"))
    case "attachments": return .attachments(try field(data, "attachments"))
    case "serviceOffers": return .serviceOffers(try field(data, "offers"), of: try field(data, "personId"))
    case "calls": return .calls(try field(data, "calls"))
    case "meetings": return .meetings(try field(data, "meetings"))
    default: return .other
    }
}
