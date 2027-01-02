// What the app asks of the server. The names are those of `Command` in crates/server/src/wire.rs, which
// a test holds this against.
import Foundation

/// Every command the app may send.
let commandsSent =
    [
        "start", "watching", "open", "older", "create", "send", "steer", "stop", "resume", "answer", "home", "addBot",
        "reportAnswer", "reportsOnward", "eraseAccount", "keepRoutines",
    ] + pageCommandsSent + callCommandsSent + settingsCommandsSent + teamCommandsSent
    + ["answerArrival"] + meetingCommandsSent
    + backgroundCommandsSent + talkingCommandsSent + botCommandsSent + careCommandsSent + storeCommandsSent
    + mineCommandsSent + keptCommandsSent
    + workCommandsSent + reachCommandsSent
    + tiesCommandsSent

public struct Command: Sendable, Equatable {
    public var type: String
    public var fields: [String: Value]
    /// Given to what the person wrote that is not a message, so that it waits on the device too.
    var written: String?

    init(type: String, fields: [String: Value], written: String? = nil) {
        self.type = type
        self.fields = fields
        self.written = written
    }

    var conversationId: String? { fields["conversationId"]?.string }

    /// What tells it from the others while it waits on the device, when it does.
    public var key: String? { written ?? messageId }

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

func messageOf(_ id: String, _ text: String, quotes: [Quote] = []) -> Value {
    var message: [String: Value] = ["id": .text(id), "text": .text(text)]
    if !quotes.isEmpty { message["quotes"] = Value(of: quotes) }
    return .object(message)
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

    static func create(
        _ conversationId: String, agentIds: [String], messageId: String, text: String, folderId: String? = nil
    ) -> Command {
        var fields: [String: Value] = [
            "agentIds": .list(agentIds.map(Value.text)), "message": messageOf(messageId, text),
        ]
        if let folderId { fields["folderId"] = .text(folderId) }
        return about("create", conversationId, fields)
    }

    static func send(_ conversationId: String, messageId: String, text: String, quotes: [Quote] = []) -> Command {
        about("send", conversationId, ["message": messageOf(messageId, text, quotes: quotes)])
    }

    static func steer(
        _ conversationId: String, agentId: String, messageId: String, text: String, quotes: [Quote] = []
    ) -> Command {
        about(
            "steer", conversationId,
            ["agentId": .text(agentId), "message": messageOf(messageId, text, quotes: quotes)])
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

    /// Tells who takes care of the server of an answer. `answer` sends its words to who makes the app too.
    static func report(_ conversationId: String, messageId: String, reason: String, note: String, answer: Bool)
        -> Command
    {
        about(
            "reportAnswer", conversationId,
            ["messageId": .text(messageId), "reason": .text(reason), "note": .text(note), "answer": .flag(answer)])
    }

    /// Whether a report also reaches who makes the app.
    static func reportsOnward() -> Command {
        Command(type: "reportsOnward", fields: [:])
    }

    /// Takes the person out of this server for good.
    static func eraseAccount() -> Command {
        Command(type: "eraseAccount", fields: [:])
    }
}
