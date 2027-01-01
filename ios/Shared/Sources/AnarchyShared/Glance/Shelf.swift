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

private let parcelsName = "parcels"
private let parcelName = "parcel.json"
/// How long what was copied and never sent stays.
private let leftFor: TimeInterval = 86_400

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

    /// Where a file of a parcel is put, each in a folder of its own, so that two of one name both stay.
    public func room(for parcel: String, at: Int) throws -> URL {
        let folder = held(parcel).appending(path: String(at), directoryHint: .isDirectory)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        return folder
    }

    public func files(of parcel: Parcel) -> [(name: String, file: URL)] {
        parcel.files.enumerated().map { at, name in
            (name, held(parcel.id).appending(path: "\(at)/\(name)"))
        }
    }

    /// What was shared and has not got to the server yet, the first first.
    public var parcels: [Parcel] {
        let names = (try? FileManager.default.contentsOfDirectory(atPath: parcelsFolder.path)) ?? []
        return names.compactMap { read("\(parcelsName)/\($0)/\(parcelName)") as Parcel? }.sorted { $0.made < $1.made }
    }

    public func keep(_ parcel: Parcel) { write(parcel, "\(parcelsName)/\(parcel.id)/\(parcelName)") }

    public func drop(_ parcel: Parcel) { drop(parcel: parcel.id) }

    /// A parcel given up before it was sent, with what was copied for it.
    public func drop(parcel: String) {
        try? FileManager.default.removeItem(at: held(parcel))
    }

    /// Clears what was copied and never sent, as when the system ended the sharing in the middle.
    public func sweep(now: Date) {
        let names = (try? FileManager.default.contentsOfDirectory(atPath: parcelsFolder.path)) ?? []
        for name in names where !FileManager.default.fileExists(atPath: held(name).appending(path: parcelName).path) {
            let changed = try? FileManager.default.attributesOfItem(atPath: held(name).path)[.modificationDate]
            if let changed = changed as? Date, now.timeIntervalSince(changed) > leftFor { drop(parcel: name) }
        }
    }

    private var parcelsFolder: URL { folder.appending(path: parcelsName, directoryHint: .isDirectory) }

    private func held(_ parcel: String) -> URL {
        parcelsFolder.appending(path: parcel, directoryHint: .isDirectory)
    }

    private func read<Held: Decodable>(_ name: String) -> Held? {
        (try? Data(contentsOf: folder.appendingPathComponent(name)))
            .flatMap { try? JSONDecoder().decode(Held.self, from: $0) }
    }

    private func write<Held: Encodable>(_ value: Held, _ name: String) {
        guard let data = try? JSONEncoder().encode(value) else { return }
        let target = folder.appendingPathComponent(name)
        try? FileManager.default.createDirectory(
            at: target.deletingLastPathComponent(), withIntermediateDirectories: true)
        var options: Data.WritingOptions = .atomic
        #if os(iOS)
            options.insert(.completeFileProtectionUntilFirstUserAuthentication)
        #endif
        try? data.write(to: target, options: options)
    }
}
