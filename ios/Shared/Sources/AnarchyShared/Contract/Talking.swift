// What the list of conversations and one conversation ask of the server and are told, apart from what every
// screen has (Contract.swift): the order the person gave the list, the folders, the search and what a reply
// quotes. As web/src/lib/protocol.ts, with only what the app shows.
import Foundation

/// A bot in the order of the person, and whether they pinned it.
public struct Ranked: Codable, Sendable, Equatable {
    public var id: String
    @Lenient public var pinned: Bool = false
}

/// Notices off, until `until` when there is an end.
public struct Muted: Codable, Sendable, Equatable {
    public var id: String
    public var until: Int64?
}

public struct Shelved: Codable, Sendable, Equatable {
    public var id: String
    public var folder: String
}

/// The order one person gave the lists, and what they took out of them.
public struct Arrangement: Codable, Sendable, Equatable {
    @Lenient public var bots: [Ranked] = []
    @Lenient public var groups: [String] = []
    @Lenient public var hidden: [String] = []
    @Lenient public var unread: [String] = []
    @Lenient public var muted: [Muted] = []
    @Lenient public var shelved: [Shelved] = []
    @Lenient public var made: [String] = []
    /// The apps of the menu; empty until the person chooses.
    @Lenient public var apps: [String] = []
    public var way: OwnWay?
}

/// A folder of conversations.
public struct Folder: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    @Lenient public var projectId: String = ""
    @Lenient public var name: String = ""
}

/// Bots the person saved to be called together.
public struct BotGroup: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    @Lenient public var name: String = ""
    @Lenient public var agentIds: [String] = []
}

/// A piece of an answer that a message of the person is about.
public struct Quote: Codable, Sendable, Equatable, Hashable {
    public var messageId: String
    @Lenient public var piece: String = ""

    public init(messageId: String, piece: String) {
        self.messageId = messageId
        self.piece = piece
    }
}

public struct FormAnswer: Codable, Sendable, Equatable {
    @Lenient public var label: String = ""
    @Lenient public var kind: String = ""
    @Lenient public var value: String = ""
}

/// What a form opened by a link brought.
public struct ArrivedForm: Codable, Sendable, Equatable {
    @Lenient public var title: String = ""
    public var from: String?
    @Lenient public var agentId: String = ""
    @Lenient public var answers: [FormAnswer] = []
}

/// A message with the words searched for, and the piece of it around them.
public struct SearchFound: Codable, Sendable, Equatable, Identifiable {
    public var conversationId: String
    @Lenient public var projectId: String = ""
    @Lenient public var title: String = ""
    public var messageId: String
    public var agentId: String?
    @Lenient public var at: Int64 = 0
    @Lenient public var before: String = ""
    @Lenient public var match: String = ""
    @Lenient public var after: String = ""

    public var id: String { messageId }
}

/// What the server understood of a recording.
public struct Heard: Codable, Sendable, Equatable {
    @Lenient public var text: String = ""
}

let talkingCommandsSent = [
    "arrange", "mute", "shelve", "hide", "search", "project", "usual", "putFolder", "removeFolder",
    "moveConversation", "setLinkCards",
]

extension Command {
    private static func talking(_ type: String, _ fields: [String: Value?]) -> Command {
        Command(type: type, fields: fields.compactMapValues { $0 })
    }

    /// Takes a bot or a channel ahead of `before`, or marks a conversation as not read when `pinned`.
    public static func arrange(_ kind: String, _ id: String, pinned: Bool, before: String? = nil) -> Command {
        talking(
            "arrange",
            ["kind": .text(kind), "id": .text(id), "pinned": .flag(pinned), "before": before.map(Value.text)])
    }

    /// Without `lasting` the notices are back on.
    public static func mute(_ kind: String, _ id: String, lasting: String? = nil) -> Command {
        talking("mute", ["kind": .text(kind), "id": .text(id), "lasting": lasting.map(Value.text)])
    }

    public static func shelve(_ agentId: String, folderId: String?) -> Command {
        talking("shelve", ["agentId": .text(agentId), "folderId": folderId.map(Value.text)])
    }

    public static func hide(_ agentIds: [String], hidden: Bool) -> Command {
        talking("hide", ["agentIds": .list(agentIds.map(Value.text)), "hidden": .flag(hidden)])
    }

    /// In one project, or in all of them without it.
    public static func search(_ text: String, projectId: String? = nil) -> Command {
        talking("search", ["text": .text(text), "projectId": projectId.map(Value.text)])
    }

    /// Another project is the one on screen.
    public static func project(_ projectId: String) -> Command {
        talking("project", ["projectId": .text(projectId)])
    }

    /// What the person always asks the bot they only greeted.
    public static func usual(_ conversationId: String) -> Command {
        talking("usual", ["conversationId": .text(conversationId)])
    }

    public static func putFolder(_ projectId: String, _ id: String, name: String) -> Command {
        talking("putFolder", ["projectId": .text(projectId), "id": .text(id), "name": .text(name)])
    }

    public static func removeFolder(_ id: String) -> Command {
        talking("removeFolder", ["id": .text(id)])
    }

    /// Without a folder the conversation is out of every one.
    public static func moveConversation(_ conversationId: String, folderId: String?) -> Command {
        talking(
            "moveConversation", ["conversationId": .text(conversationId), "folderId": folderId.map(Value.text)])
    }

    /// Whether an answer with a link shows what is behind it.
    public static func setLinkCards(_ on: Bool) -> Command {
        talking("setLinkCards", ["on": .flag(on)])
    }
}
