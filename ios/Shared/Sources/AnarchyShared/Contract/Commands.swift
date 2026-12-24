// What the app asks of the server. The names are those of `Command` in crates/server/src/wire.rs, which
// a test holds this against.
import Foundation

/// Every command the app may send.
let commandsSent = [
    "start", "watching", "open", "older", "create", "send", "steer", "stop", "resume", "answer", "home", "addBot",
]

/// A value of a command, as it goes on the wire and waits on the device.
public enum Value: Codable, Sendable, Equatable {
    case text(String)
    case number(Int64)
    case list([Value])
    case object([String: Value])

    public init(from decoder: any Decoder) throws {
        let container = try decoder.singleValueContainer()
        if let text = try? container.decode(String.self) {
            self = .text(text)
        } else if let number = try? container.decode(Int64.self) {
            self = .number(number)
        } else if let list = try? container.decode([Value].self) {
            self = .list(list)
        } else {
            self = .object(try container.decode([String: Value].self))
        }
    }

    public func encode(to encoder: any Encoder) throws {
        var container = encoder.singleValueContainer()
        switch self {
        case .text(let text): try container.encode(text)
        case .number(let number): try container.encode(number)
        case .list(let list): try container.encode(list)
        case .object(let object): try container.encode(object)
        }
    }

    var string: String? {
        if case .text(let text) = self { text } else { nil }
    }

    subscript(name: String) -> Value? {
        if case .object(let object) = self { object[name] } else { nil }
    }
}

public struct Command: Sendable, Equatable {
    public var type: String
    public var fields: [String: Value]

    var conversationId: String? { fields["conversationId"]?.string }

    /// A message of the person: it waits without a connection, even after the app is closed.
    var isMessage: Bool { ["create", "send", "steer"].contains(type) }
    public var messageId: String? { fields["message"]?["id"]?.string }
    var messageText: String? { fields["message"]?["text"]?.string }

    func frame(_ request: Int64) -> String {
        json(fields.merging(["type": .text(type), "request": .number(request)]) { _, ours in ours })
    }
}

/// An object of the wire as text, its names in order.
func json(_ object: [String: Value]) -> String {
    let encoder = JSONEncoder()
    encoder.outputFormatting = .sortedKeys
    let data = (try? encoder.encode(object)) ?? Data()
    return String(decoding: data, as: UTF8.self)
}

private func written(_ id: String, _ text: String) -> Value {
    .object(["id": .text(id), "text": .text(text)])
}

private func about(_ type: String, _ conversationId: String, _ more: [String: Value] = [:]) -> Command {
    Command(type: type, fields: more.merging(["conversationId": .text(conversationId)]) { _, ours in ours })
}

enum Commands {
    static func open(_ conversationId: String) -> Command {
        about("open", conversationId)
    }

    static func older(_ conversationId: String, before: String) -> Command {
        about("older", conversationId, ["before": .text(before)])
    }

    static func create(_ conversationId: String, agentIds: [String], messageId: String, text: String) -> Command {
        about(
            "create", conversationId,
            ["agentIds": .list(agentIds.map(Value.text)), "message": written(messageId, text)])
    }

    static func send(_ conversationId: String, messageId: String, text: String) -> Command {
        about("send", conversationId, ["message": written(messageId, text)])
    }

    static func steer(_ conversationId: String, agentId: String, messageId: String, text: String) -> Command {
        about("steer", conversationId, ["agentId": .text(agentId), "message": written(messageId, text)])
    }

    static func stop(_ conversationId: String, agentId: String) -> Command {
        about("stop", conversationId, ["agentId": .text(agentId)])
    }

    static func resume(_ conversationId: String, agentId: String) -> Command {
        about("resume", conversationId, ["agentId": .text(agentId)])
    }

    static func answer(_ approvalId: String, _ answer: String, text: String = "") -> Command {
        var fields: [String: Value] = ["approvalId": .text(approvalId), "answer": .text(answer)]
        if !text.isEmpty { fields["text"] = .text(text) }
        return Command(type: "answer", fields: fields)
    }

    static func home() -> Command {
        Command(type: "home", fields: [:])
    }

    static func addBot(_ agentId: String, name: String, does: String, shape: String, color: String) -> Command {
        let fields = [
            "agentId": agentId, "name": name, "role": does, "instructions": does, "shape": shape, "color": color,
        ]
        return Command(type: "addBot", fields: fields.mapValues(Value.text))
    }
}
