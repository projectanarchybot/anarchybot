// What the page "about" reads of the server: what the bots know of the person.

/// What a sentence was before it was corrected.
public struct Former: Codable, Sendable, Equatable {
    public var text: String
    @Lenient public var since: Int64 = 0
    @Lenient public var until: Int64 = 0
}

public struct FactSource: Codable, Sendable, Equatable {
    public var id: String
}

/// A sentence the bots know about the person.
public struct Fact: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    @Lenient public var agentId: String = ""
    public var text: String
    public var subject: String?
    public var origin: String?
    /// The person said or accepted it. Otherwise a bot only supposed it.
    @Lenient public var confirmed: Bool = false
    @Lenient public var pinned: Bool = false
    @Lenient public var at: Int64 = 0
    @Lenient public var usedAt: Int64 = 0
    public var conversation: FactSource?
    public var former: Former?
}

/// A note that waits for a yes: a sentence, or the change of a page, which has a title.
public struct Proposal: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    @Lenient public var agentId: String = ""
    public var title: String?
    @Lenient public var text: String = ""
    public var subject: String?
    public var origin: String?
}

public struct MemoryOverview: Codable, Sendable, Equatable {
    @Lenient public var proposals: [Proposal] = []
}

/// One of the two sentences of a finding. One of instructions has no note.
public struct Side: Codable, Sendable, Equatable {
    public var text: String
    public var noteId: String?
    @Lenient public var agentId: String = ""
    public var origin: String?
    public var at: Int64?
}

/// What repeats (`repeat`) or clashes (`clash`) among what is kept.
public struct Finding: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    public var kind: String
    public var one: Side
    public var other: Side
}

public struct Findings: Codable, Sendable, Equatable {
    @Lenient public var list: [Finding] = []
}

/// The file of a document the person keeps, served at `/documents/{itemId}`.
public struct KeptFile: Codable, Sendable, Equatable {
    public var itemId: String
    @Lenient public var name: String = ""
    @Lenient public var `extension`: String = ""
    @Lenient public var kind: String = ""
    @Lenient public var bytes: Int64 = 0
}
