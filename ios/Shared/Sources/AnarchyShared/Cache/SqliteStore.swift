// The store of a device: a small database of its own, the system's.
import Foundation

#if canImport(SQLite3)
    import SQLite3
#else
    import CSQLite
#endif

private let conversationKey = "conversation:"
private let pageKey = "page:"
/// Tells SQLite to copy what it is given, as it does not outlive the call.
private let copied = unsafeBitCast(-1, to: sqlite3_destructor_type.self)

public struct StoreFailure: Error {
    public var code: Int32
}

/// Closed with the last that holds it. A deinit of an actor's own would ask for a newer system.
private final class Handle {
    var database: OpaquePointer?

    deinit {
        sqlite3_close(database)
    }
}

@TeamActor
public final class SqliteStore: Store {
    private let handle = Handle()

    public init(file: URL) throws {
        let code = sqlite3_open(file.path, &handle.database)
        guard code == SQLITE_OK else { throw StoreFailure(code: code) }
        run("CREATE TABLE IF NOT EXISTS seen (name TEXT PRIMARY KEY, json TEXT NOT NULL)")
        run("CREATE TABLE IF NOT EXISTS outbox (message TEXT PRIMARY KEY, type TEXT NOT NULL, fields TEXT NOT NULL)")
    }

    /// What fails to be kept is asked of the server again.
    private func run(_ sql: String, _ values: [String] = []) {
        _ = rows(sql, values)
    }

    /// Every column of every row, as text.
    private func rows(_ sql: String, _ values: [String] = []) -> [[String]] {
        var statement: OpaquePointer?
        guard sqlite3_prepare_v2(handle.database, sql, -1, &statement, nil) == SQLITE_OK else { return [] }
        defer { sqlite3_finalize(statement) }
        for (at, value) in values.enumerated() {
            sqlite3_bind_text(statement, Int32(at + 1), value, -1, copied)
        }
        var found: [[String]] = []
        while sqlite3_step(statement) == SQLITE_ROW {
            found.append(
                (0..<sqlite3_column_count(statement)).map { column in
                    sqlite3_column_text(statement, column).map { String(cString: $0) } ?? ""
                })
        }
        return found
    }

    private func write(_ name: String, _ value: some Encodable) {
        guard let data = try? JSONEncoder().encode(value) else { return }
        run("INSERT OR REPLACE INTO seen (name, json) VALUES (?, ?)", [name, String(decoding: data, as: UTF8.self)])
    }

    private func read<Value: Decodable>(_: Value.Type, _ sql: String, _ value: String) -> [Value] {
        rows(sql, [value]).compactMap { try? JSONDecoder().decode(Value.self, from: Data($0[0].utf8)) }
    }

    public func load() -> Kept {
        let one = "SELECT json FROM seen WHERE name = ?"
        return Kept(
            workspace: read(Workspace.self, one, "workspace").first,
            home: read(Home.self, one, "home").first,
            conversations: read(Conversation.self, "SELECT json FROM seen WHERE name LIKE ?", "\(conversationKey)%"))
    }

    public func keep(_ workspace: Workspace) {
        write("workspace", workspace)
    }

    public func keep(_ home: Home) {
        write("home", home)
    }

    public func keep(_ conversation: Conversation) {
        write(conversationKey + conversation.id, conversation)
    }

    public func keep(_ name: String, _ json: String) {
        run("INSERT OR REPLACE INTO seen (name, json) VALUES (?, ?)", [pageKey + name, json])
    }

    public func kept(_ name: String) -> String? {
        rows("SELECT json FROM seen WHERE name = ?", [pageKey + name]).first?.first
    }

    public func keepOnly(_ conversationIds: Set<String>) {
        for row in rows("SELECT name FROM seen WHERE name LIKE ?", ["\(conversationKey)%"]) {
            if !conversationIds.contains(String(row[0].dropFirst(conversationKey.count))) {
                run("DELETE FROM seen WHERE name = ?", [row[0]])
            }
        }
    }

    public func waiting() -> [Command] {
        rows("SELECT type, fields, message FROM outbox ORDER BY rowid").compactMap { row in
            (try? JSONDecoder().decode([String: Value].self, from: Data(row[1].utf8))).map {
                // The column named `message` holds the key: a message is told by its own id.
                var command = Command(type: row[0], fields: $0)
                if command.messageId == nil { command.written = row[2] }
                return command
            }
        }
    }

    public func hold(_ command: Command) {
        guard let key = command.key else { return }
        run(
            "INSERT OR IGNORE INTO outbox (message, type, fields) VALUES (?, ?, ?)",
            [key, command.type, json(command.fields)])
    }

    public func release(_ command: Command) {
        run("DELETE FROM outbox WHERE message = ?", [command.key ?? ""])
    }

    public func erase() {
        run("DELETE FROM seen")
        run("DELETE FROM outbox")
    }
}
