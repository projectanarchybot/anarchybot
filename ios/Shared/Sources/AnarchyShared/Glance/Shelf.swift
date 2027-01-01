// What the app and its widgets have in common, in a folder of both: the team as the app last saw it, what
// was read for the widgets and what was pressed on them. Protected until the first unlock.
import Foundation

/// The team as the widgets draw it, and in which language.
public struct Snapshot: Codable, Sendable, Equatable {
    public var server: String
    public var workspace: Workspace
    public var language: String

    public init(server: String, workspace: Workspace, language: String) {
        self.server = server
        self.workspace = workspace
        self.language = language
    }

    public var team: TeamState {
        var state = TeamState()
        state.workspace = workspace
        return state
    }
}

/// The same press is one press for this long: a second touch of an impatient finger adds nothing.
private let pressesKept = 20

public struct Shelf: Sendable {
    private let folder: URL

    public init(folder: URL) {
        self.folder = folder
    }

    public var snapshot: Snapshot? { read("team.json") }

    public var fetched: Fetched { read("fetched.json") ?? Fetched() }

    public var pending: [Pending] { read("pending.json") ?? [] }

    public func keep(_ snapshot: Snapshot) { write(snapshot, "team.json") }

    public func keep(_ fetched: Fetched) { write(fetched, "fetched.json") }

    /// What was pressed waits here until the server takes it.
    public func press(_ pressed: Pending) {
        var all = pending
        if all.contains(where: { $0.server == pressed.server && $0.act.key == pressed.act.key }) { return }
        all.append(pressed)
        write(Array(all.suffix(pressesKept)), "pending.json")
    }

    public func settle(_ done: [Pending]) {
        write(pending.filter { !done.contains($0) }, "pending.json")
    }

    /// Leaving the server empties every widget.
    public func forget() {
        try? FileManager.default.removeItem(at: folder)
    }

    private func read<Held: Decodable>(_ name: String) -> Held? {
        (try? Data(contentsOf: folder.appendingPathComponent(name)))
            .flatMap { try? JSONDecoder().decode(Held.self, from: $0) }
    }

    private func write<Held: Encodable>(_ value: Held, _ name: String) {
        guard let data = try? JSONEncoder().encode(value) else { return }
        try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        var options: Data.WritingOptions = .atomic
        #if os(iOS)
            options.insert(.completeFileProtectionUntilFirstUserAuthentication)
        #endif
        try? data.write(to: folder.appendingPathComponent(name), options: options)
    }
}
