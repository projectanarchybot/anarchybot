// The files of bots the person chose, made ready on the phone before anything is sent
// (web/src/sharing/sources.ts and attached.ts).
import Foundation

/// As the server holds them to, once what the attachments of skills hold is out.
private let largestRead = 400_000
/// With the attachments in: what the files of bots may carry of them, written as text.
public let largestBotFiles: Int64 = 42_000_000
private let mostFiles = 100

/// Only texts of the formats that are read, out of what a folder of another program has.
public func isBotFile(_ path: String) -> Bool {
    let lower = path.lowercased()
    let ours = lower.hasSuffix(".json") || lower.hasSuffix(".md")
    let theirs = path.split(separator: "/").dropLast().contains { $0 == "node_modules" || $0 == ".git" }
    return ours && !theirs
}

/// What the attachment of a skill holds, to be kept on the server before the file is accepted.
public struct SkillAttachment: Sendable {
    public let name: String
    private let data: String
    /// Where its entry is in the file.
    fileprivate let path: [FieldStep]

    fileprivate init(name: String, data: String, path: [FieldStep]) {
        self.name = name
        self.data = data
        self.path = path
    }

    public func bytes() -> Data { Data(base64Encoded: data, options: .ignoreUnknownCharacters) ?? Data() }
}

private enum FieldStep: Sendable {
    case name(String)
    case at(Int)
}

/// One file of bots without what its attachments hold, and how to put them back as kept here.
public struct Slim: Sendable {
    public let source: BotSource
    public let carried: [SkillAttachment]
    private let whole: Value?
    /// Every entry of an attachment, also those that hold nothing.
    private let entries: [[FieldStep]]

    fileprivate init(
        _ source: BotSource, whole: Value? = nil, entries: [[FieldStep]] = [], carried: [SkillAttachment] = []
    ) {
        self.source = source
        self.whole = whole
        self.entries = entries
        self.carried = carried
    }

    /// With the ids of what was kept, in the order of `carried`.
    public func kept(_ ids: [String]) -> BotSource {
        guard let whole else { return source }
        let found = zip(carried, ids).map { (path: $0.path, id: $1) }
        let rewritten = entries.reduce(whole) { file, path in
            let id = found.first { same($0.path, path) }?.id
            return file.changing(path[...]) { one in
                var fields = one.fields
                fields["data"] = nil
                // Which file kept here it is, only this phone says.
                fields["id"] = id.map(Value.text)
                return .object(fields)
            }
        }
        return BotSource(path: source.path, text: json(rewritten.fields))
    }
}

private func same(_ one: [FieldStep], _ other: [FieldStep]) -> Bool {
    one.count == other.count
        && zip(one, other).allSatisfy { step in
            switch step {
            case (.name(let a), .name(let b)): a == b
            case (.at(let a), .at(let b)): a == b
            default: false
            }
        }
}

extension Value {
    fileprivate func changing(_ path: ArraySlice<FieldStep>, _ change: (Value) -> Value) -> Value {
        guard let step = path.first else { return change(self) }
        switch (step, self) {
        case (.name(let name), .object(var fields)):
            fields[name] = fields[name]?.changing(path.dropFirst(), change)
            return .object(fields)
        case (.at(let at), .list(var items)) where items.indices.contains(at):
            items[at] = items[at].changing(path.dropFirst(), change)
            return .list(items)
        default: return self
        }
    }
}

/// Where the attachments of the skills of one bot are, or of the skills of nobody, with what each holds.
private func gathered(_ one: Value, _ under: [FieldStep]) -> [(path: [FieldStep], entry: Value)] {
    (one["skills"]?.items ?? []).enumerated().flatMap { at, skill in
        (skill["files"]?.items ?? []).enumerated().map { file, entry in
            (path: under + [.name("skills"), .at(at), .name("files"), .at(file)], entry: entry)
        }
    }
}

public func slim(_ source: BotSource) -> Slim {
    let text = source.text.hasPrefix("\u{FEFF}") ? String(source.text.dropFirst()) : source.text
    // Not one of ours: the server says so.
    guard source.path.lowercased().hasSuffix(".json"),
        let whole = try? JSONDecoder().decode(Value.self, from: Data(text.utf8)), case .object = whole
    else { return Slim(source) }
    let found =
        gathered(whole, [])
        + (whole["bots"]?.items ?? []).enumerated().flatMap { gathered($1, [.name("bots"), .at($0)]) }
    let carried = found.compactMap { path, entry in
        entry["data"]?.string.map { SkillAttachment(name: entry["name"]?.string ?? "", data: $0, path: path) }
    }
    let entries = found.map(\.path)
    let unkept = Slim(source, whole: whole, entries: entries, carried: carried)
    return Slim(unkept.kept([]), whole: whole, entries: entries, carried: carried)
}

/// Why the files chosen cannot be read, a key of the words, or nothing.
public func problemOfBotFiles(_ files: Int, bytes: Int64) -> String? {
    if files == 0 { return "notOurs" }
    if files > mostFiles { return "tooMany" }
    return bytes > largestBotFiles ? "tooBig" : nil
}

/// Whether what is left of the files to be read is more than the server takes.
public func tooBigToRead(_ files: [Slim]) -> Bool {
    files.reduce(0) { $0 + $1.source.text.utf8.count } > largestRead
}

/// How many notes a text of memory lists.
public func notesIn(_ memories: String) -> Int {
    let note = /^\s*([-*•]|\d+[.)])\s+\S/
    return memories.split(separator: "\n").filter { $0.prefixMatch(of: note) != nil }.count
}

/// The name of a file of bots, as web/src/lib/download.ts makes it.
public func botFileName(_ name: String, fallback: String) -> String {
    let kept = name.filter { $0.isLetter || $0.isNumber || " _-".contains($0) }.trimmingCharacters(in: .whitespaces)
    return (kept.isEmpty ? fallback : kept) + ".bot.json"
}
