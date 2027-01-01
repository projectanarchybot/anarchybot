// What another app hands over with "share": what it is held to, what is written of it to a bot and how it waits
// on the device until it went. As android/app/src/main/kotlin/anarchy/app/Shared.kt.
import Foundation

/// As the server holds them to (crates/core/src/attachments.rs and crates/store/src/attachments.rs).
public let largestSharedFile: Int64 = 25 * 1024 * 1024
public let mostSharedFiles = 100
public let longestSharedText = 100_000
public let longestSharedName = 120
private let longestNoteName = 60

/// What is done with what came.
public enum ShareChoice: String, Codable, Sendable, CaseIterable {
    /// The first bot reads it and decides, makes a task of it, it is put in a conversation, or kept in the files.
    case decide, task, put, keep
}

/// What the person sent to be shared, until the server has it. The ids are chosen here, once, so that a second
/// try is not a second message.
public struct Parcel: Codable, Sendable, Equatable, Identifiable {
    public var id = newId()
    /// `Server.key`, and who was looking: it goes to no other.
    public var server: String
    public var person: String
    public var choice: ShareChoice
    /// Who takes part in a conversation still to be begun.
    public var bots: [String] = []
    public var conversationId = newId()
    /// Whether the conversation was already there.
    public var existing = false
    public var messageId = newId()
    public var note = ""
    public var text: String
    /// The names of the files, as `Shelf.files(of:)` finds them.
    public var files: [String] = []
    public var made = now()

    public init(server: String, person: String, choice: ShareChoice, text: String = "") {
        self.server = server
        self.person = person
        self.choice = choice
        self.text = text
    }

    /// The message a bot is told.
    public func written(_ words: any Words) -> String {
        let said = note.trimmingCharacters(in: .whitespacesAndNewlines)
        let request =
            switch choice {
            case .decide: words.share_decideRequest
            case .task: words.share_taskRequest
            case .put: said.isEmpty ? words.share_putRequest : ""
            case .keep: ""
            }
        return [request, said, text].filter { !$0.isEmpty }.joined(separator: "\n\n")
    }
}

/// A name that stays inside its folder, its ending kept.
public func safeName(_ name: String) -> String {
    let last = name.split(separator: "/").last.map(String.init) ?? ""
    let shown = last.unicodeScalars.filter { $0.properties.generalCategory != .control }
    let visible = String(String.UnicodeScalarView(shown))
    let trimmed = visible.trimmingCharacters(in: .whitespaces).drop { $0 == "." }
    return trimmed.isEmpty ? "file" : String(trimmed.suffix(longestSharedName))
}

/// What came as words, each said once: an app often gives the title or the address inside the text too.
public func sharedText(_ parts: [String]) -> String {
    var kept: [String] = []
    for part in parts.map({ $0.trimmingCharacters(in: .whitespacesAndNewlines) }) where !part.isEmpty {
        if kept.contains(where: { $0.contains(part) }) { continue }
        kept.removeAll { part.contains($0) }
        kept.append(part)
    }
    return String(kept.joined(separator: "\n").prefix(longestSharedText))
}

/// The name of the file a text is kept as: its first line, or the site of an address.
public func noteName(_ text: String, _ pages: any PageWords) -> String {
    let first = text.split(separator: "\n").first.map { String($0).trimmingCharacters(in: .whitespaces) } ?? ""
    let address = URL(string: first)
    let site = address?.scheme?.hasPrefix("http") == true ? address?.host() : nil
    let plain = (site ?? first).filter { !"/\\:".contains($0) }.trimmingCharacters(in: .whitespaces)
    let name = plain.isEmpty ? pages.shelf_text : String(plain.prefix(longestNoteName))
    return safeName("\(name).txt")
}

/// Where a message can be put: a conversation, or one still to be begun with a bot that has none of its own.
public struct ShareTarget: Sendable, Equatable, Identifiable {
    public let id: String
    public let name: String
    /// The bot the conversation is still to be begun with.
    public let botId: String?
}

public func shareTargets(_ team: TeamState) -> [ShareTarget] {
    let conversations = team.workspace?.conversations ?? []
    let begun = team.bots.filter { bot in !conversations.contains { $0.agentIds == [bot.id] } }
    return conversations.map { ShareTarget(id: $0.id, name: $0.title, botId: nil) }
        + begun.map { ShareTarget(id: $0.id, name: $0.name, botId: $0.id) }
}

extension Parcel {
    /// Where it goes: what is put goes to what was chosen, what a bot is to read begins a conversation with it.
    public mutating func aim(_ target: ShareTarget?, helper: String?) {
        switch choice {
        case .keep: return
        case .put:
            existing = target != nil && target?.botId == nil
            bots = target?.botId.map { [$0] } ?? []
            if existing, let target { conversationId = target.id }
        case .decide, .task:
            existing = false
            bots = helper.map { [$0] } ?? []
        }
    }
}
