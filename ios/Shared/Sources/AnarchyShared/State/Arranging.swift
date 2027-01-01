// What the list of conversations shows and what may be done with each line, as web/src/shell and
// web/src/search, and what a reply and a greeting are in a conversation.
import Foundation

/// The server takes no more quotes than this in one message.
private let mostQuotes = 10
/// How much of a message stands for the whole of it.
private let excerptMost = 80
/// A message longer than this was more than a greeting.
private let greeting = 30
/// What changes the order of the person.
let arrangingCommands: Set = ["arrange", "mute", "shelve", "hide"]

extension Arrangement {
    /// The order with what was just done to it, before the server says so.
    func after(_ writes: [Write]) -> Arrangement {
        writes.reduce(self) { order, write in
            var order = order
            let fields = write.command.fields
            let id = fields["id"]?.string ?? fields["agentId"]?.string ?? ""
            switch write.command.type {
            case "arrange": order.arrange(fields, id)
            case "mute":
                order.muted.removeAll { $0.id == id }
                if fields["lasting"] != nil { order.muted.append(Muted(id: id)) }
            case "shelve":
                order.shelved.removeAll { $0.id == id }
                if let folder = fields["folderId"]?.string { order.shelved.append(Shelved(id: id, folder: folder)) }
            case "hide":
                let ids = fields["agentIds"]?.items.compactMap(\.string) ?? []
                order.hidden.removeAll { ids.contains($0) }
                if fields["hidden"]?.isYes == true { order.hidden += ids }
            default: break
            }
            return order
        }
    }

    private mutating func arrange(_ fields: [String: Value], _ id: String) {
        let pinned = fields["pinned"]?.isYes == true
        let before = fields["before"]?.string
        switch fields["kind"]?.string {
        case "bot":
            bots.removeAll { $0.id == id }
            bots.insert(Ranked(id: id, pinned: pinned), at: bots.firstIndex { $0.id == before } ?? bots.endIndex)
        case "group":
            groups.removeAll { $0 == id }
            if pinned { groups.insert(id, at: before.flatMap { groups.firstIndex(of: $0) } ?? groups.endIndex) }
        case "unread":
            unread.removeAll { $0 == id }
            if pinned { unread.append(id) }
        case "made":
            made.removeAll { $0 == id }
            if pinned { made.append(id) }
        default: break
        }
    }
}

extension Array {
    /// The list in the order the person gave it. What they never moved stays after, as it came.
    func ordered(by order: [String], _ id: (Element) -> String) -> [Element] {
        enumerated().sorted {
            let first = order.firstIndex(of: id($0.element)) ?? order.count
            let second = order.firstIndex(of: id($1.element)) ?? order.count
            return (first, $0.offset) < (second, $1.offset)
        }
        .map(\.element)
    }
}

extension TeamState {
    /// The order of the person, as they last left it.
    public var arranged: Arrangement { order.after(writes) }
}

/// What the list of conversations shows, in its order.
public struct ContactList: Sendable {
    public struct Shelf: Sendable, Identifiable {
        public let folder: Folder
        public let bots: [Agent]
        public var id: String { folder.id }
    }

    private let all: [ConversationSummary]
    /// The folders the person keeps a bot of the list in, with their bots. The assistant stays out.
    public let shelves: [Shelf]
    public let bots: [Agent]
    public let hidden: [Agent]
    /// The conversation touching a bot opens: its latest one alone.
    public let latest: [String: ConversationSummary]
    public let groups: [ConversationSummary]
    public let folders: [Folder]
    /// What neither a bot nor a channel opens.
    public let older: [ConversationSummary]
    public let pinned: Set<String>

    public init(_ team: TeamState) {
        let order = team.arranged
        let all = team.workspace?.conversations ?? []
        let everyone = team.bots
        let listed = everyone.filter { !order.hidden.contains($0.id) }
        self.all = all
        folders = team.workspace?.folders ?? []
        shelves = folders.compactMap { folder in
            let inside = Set(order.shelved.filter { $0.folder == folder.id }.map(\.id))
            let bots = listed.filter { $0.id != team.assistantId && inside.contains($0.id) }
            return bots.isEmpty ? nil : Shelf(folder: folder, bots: bots)
        }
        let shelved = Set(shelves.flatMap(\.bots).map(\.id))
        bots = listed.filter { !shelved.contains($0.id) }
        hidden = everyone.filter { order.hidden.contains($0.id) }
        var latest: [String: ConversationSummary] = [:]
        for bot in everyone { latest[bot.id] = all.first { $0.agentIds == [bot.id] } }
        self.latest = latest
        let opened = Set(latest.values.map(\.id))
        let loose = all.filter { $0.folderId == nil }
        groups = loose.filter { $0.agentIds.count > 1 }.ordered(by: order.groups, \.id)
        older = loose.filter { $0.agentIds.count <= 1 && !opened.contains($0.id) }
        pinned = Set(order.bots.filter(\.pinned).map(\.id) + order.groups)
    }

    public func inside(_ folderId: String) -> [ConversationSummary] {
        all.filter { $0.folderId == folderId }
    }
}

/// One line of the list that can be moved. `rows` are those it moves among, in the order they are in.
public struct Movable: Sendable, Identifiable, Equatable {
    public enum Kind: String, Sendable {
        case bot, group
    }

    public enum Move: Sendable {
        case pin, unpin, up, down
    }

    public struct Spot: Sendable, Equatable {
        public let move: Move
        public let before: String?
        public let pinned: Bool
    }

    public let kind: Kind
    public let id: String
    public let name: String
    /// What is marked as not read. Nothing for a bot never spoken to.
    public let conversationId: String?
    public let rows: [String]

    public init(kind: Kind, id: String, name: String, conversationId: String?, rows: [String]) {
        self.kind = kind
        self.id = id
        self.name = name
        self.conversationId = conversationId
        self.rows = rows
    }

    /// Where each move takes the line. One that would change nothing is left out.
    public func moves(pinned: Set<String>) -> [Spot] {
        let at = rows.firstIndex(of: id) ?? 0
        let others = rows.filter { $0 != id }
        let isPinned = pinned.contains(id)
        let top = others.filter { pinned.contains($0) }.count
        func to(_ move: Move, _ index: Int, _ stays: Bool) -> Spot {
            Spot(move: move, before: others.indices.contains(index) ? others[index] : nil, pinned: stays)
        }
        // The channels that are not pinned go by when they were last used: nothing else orders them.
        let free = kind != .group || isPinned
        var spots = [isPinned ? to(.unpin, top, false) : to(.pin, top, true)]
        if free && at > 0 { spots.append(to(.up, at - 1, pinned.contains(rows[at - 1]))) }
        if free && at + 1 < rows.count && (kind != .group || pinned.contains(rows[at + 1])) {
            spots.append(to(.down, at + 1, pinned.contains(rows[at + 1])))
        }
        return spots
    }
}

/// A bot called by name, or a conversation kept to be read or pinned.
public struct SearchHit: Sendable, Identifiable {
    public let id: String
    public let agentId: String?
    public let title: String
    public let note: String
    public let conversationId: String?
    public let unread: Bool

    private static func plain(_ text: String) -> String {
        text.folding(options: [.caseInsensitive, .diacriticInsensitive], locale: nil)
    }

    public static func bots(_ team: TeamState, _ words: any Words, named typed: String) -> [SearchHit] {
        team.bots.filter { plain($0.name).hasPrefix(plain(typed)) }.map { bot in
            let conversation = team.workspace?.conversations.first { $0.agentIds == [bot.id] }
            return SearchHit(
                id: bot.id, agentId: bot.id, title: words.contacts_talkTo(bot.name), note: words.contacts_opens,
                conversationId: conversation?.id, unread: false)
        }
    }

    public static func kept(_ team: TeamState, unread: Bool, typed: String) -> [SearchHit] {
        let order = team.arranged
        let all = team.workspace?.conversations ?? []
        let pinnedBots = order.bots.filter(\.pinned).compactMap { bot in all.first { $0.agentIds == [bot.id] }?.id }
        let chosen = Set(unread ? order.unread : order.groups + pinnedBots)
        return all.filter { chosen.contains($0.id) }.map { one in
            let names = one.agentIds.map { team.agent($0).name }.joined(separator: ", ")
            return SearchHit(
                id: one.id, agentId: one.agentIds.first, title: one.title,
                note: [names, one.latest].filter { !$0.isEmpty }.joined(separator: ", "), conversationId: one.id,
                unread: order.unread.contains(one.id))
        }
        .filter { typed.isEmpty || plain("\($0.title) \($0.note)").contains(plain(typed)) }
    }
}

private func replaced(_ text: String, _ pattern: String, with: String) -> String {
    text.replacingOccurrences(of: pattern, with: with, options: .regularExpression)
}

/// The words that stand for an answer someone replies to (web/src/conversation/quoting.ts): the first
/// sentence of the first line, without its marks.
public func excerptOf(_ markdown: String) -> String {
    for line in markdown.split(whereSeparator: \.isNewline) {
        if line.drop(while: \.isWhitespace).hasPrefix("```") { continue }
        var plain = replaced(String(line), #"!?\[([^\]]*)\]\([^)]*\)"#, with: "$1")
        plain = replaced(plain, #"^(\s*([#>]+|[-*+](?=[\s*])|\d+[.)]|\[[ xX]\]))+\s*"#, with: "")
        plain = replaced(plain, #"\*\*|__|~~|[*`|]"#, with: " ")
        plain = replaced(plain, #"\s+"#, with: " ").trimmingCharacters(in: .whitespaces)
        guard plain.contains(where: { $0.isLetter || $0.isNumber }) else { continue }
        if let end = plain.range(of: #"(?<=[.!?…])\s"#, options: .regularExpression) {
            plain = String(plain[..<end.lowerBound])
        }
        return String(plain.prefix(excerptMost))
    }
    return ""
}

extension [Quote] {
    public func replying(to message: Message) -> [Quote] {
        let quote = Quote(messageId: message.id, piece: excerptOf(message.text))
        return quote.piece.isEmpty || contains(quote) ? self : Array((self + [quote]).suffix(mostQuotes))
    }
}

/// The message that may have been a greeting: the last thing the person said, short and already answered.
public func greetedIn(_ messages: [Message]) -> String? {
    let last = messages.suffix(2)
    guard last.count == 2, let said = last.first, let answer = last.last else { return nil }
    let answered = answer.agentId != nil && !answer.open
    return answered && said.agentId == nil && said.text.count <= greeting ? said.id : nil
}

/// What was said, after what a field holds: without the full stop a sentence is given.
public func dictated(_ typed: String, _ said: String) -> String {
    var said = said.trimmingCharacters(in: .whitespacesAndNewlines)
    while let last = said.last, ".!?…".contains(last) { said.removeLast() }
    return [typed.trimmingCharacters(in: .whitespacesAndNewlines), said].filter { !$0.isEmpty }.joined(separator: " ")
}
