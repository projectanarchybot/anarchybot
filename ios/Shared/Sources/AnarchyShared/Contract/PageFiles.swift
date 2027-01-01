// The files of the person and of the bots, as the page of files reads them (crates/server/src/shelf.rs).

public struct ChangedBy: Codable, Sendable, Equatable {
    public var person: String?
    public var agent: String?
}

public struct FileEntry: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    /// As it was given, with its ending.
    public var name: String
    @Lenient public var `extension`: String = ""
    @Lenient public var kind: String = ""
    @Lenient public var bytes: Int64 = 0
    /// When it was last changed, or given.
    @Lenient public var at: Int64 = 0
    public var pages: Int?
    /// Absent for a document.
    public var conversationId: String?
    /// The bot that made or changed it, or the one of its conversation.
    public var agentId: String?
    @Lenient public var made: Bool = false
    public var changedBy: ChangedBy?
    public var folder: String?
}

public struct FileFolder: Codable, Sendable, Equatable, Identifiable {
    public var id: String
    public var name: String
    public var parent: String?
    @Lenient public var count: Int = 0
}

/// `total` counts every file the person sees, whatever was asked.
public struct FileList: Codable, Sendable, Equatable {
    @Lenient public var folders: [FileFolder] = []
    @Lenient public var total: Int = 0
    @Lenient public var files: [FileEntry] = []
}

/// One change of a sheet or of a text.
public struct ShelfChange: Codable, Sendable, Equatable, Identifiable {
    public var seq: Int64
    @Lenient public var at: Int64 = 0
    public var person: String?
    public var agent: String?
    public var cell: String?
    @Lenient public var before: String = ""
    @Lenient public var after: String = ""

    public var id: Int64 { seq }
}
