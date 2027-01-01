// What tells whether the app and the server understand each other, and what is newer than this app: as the
// server keeps it for the apps, and as the store of Apple has it.
import Foundation

#if canImport(FoundationNetworking)
    import FoundationNetworking
#endif

/// The contract this app speaks, and the oldest one of a server it takes. A test says others.
public struct Numbers: Sendable, Equatable {
    public var speaks: Int
    public var least: Int

    public init(speaks: Int = Contract.speaks, least: Int = Contract.least) {
        self.speaks = speaks
        self.least = least
    }

    /// Why the two cannot speak, or nothing when they can.
    func apart(from server: Greeting) -> LinkState? {
        if server.least > speaks { return .appTooOld }
        if server.contract < least { return .serverTooOld(name: server.name) }
        return nil
    }
}

/// `1.10.0` against `1.9.3`. What is not three numbers is never newer.
public func isNewer(_ found: String, than mine: String) -> Bool {
    func numbers(_ version: String) -> [Int]? {
        let parts = version.split(separator: ".", omittingEmptySubsequences: false)
        let read = parts.compactMap { Int($0) }
        return parts.count == 3 && read.count == 3 ? read : nil
    }
    guard let one = numbers(found), let other = numbers(mine) else { return false }
    return other.lexicographicallyPrecedes(one)
}

/// This app as the store has it.
public struct StoreApp: Sendable, Equatable {
    public var version: String
    /// Its page there.
    public var page: String

    public init(version: String, page: String) {
        self.version = version
        self.page = page
    }
}

private struct Listed: Decodable {
    struct Result: Decodable {
        let version: String
        let trackViewUrl: String
    }

    let results: [Result]
}

func storeApp(in data: Data) -> StoreApp? {
    guard let found = (try? JSONDecoder().decode(Listed.self, from: data))?.results.first,
        found.trackViewUrl.hasPrefix("https://apps.apple.com/")
    else { return nil }
    return StoreApp(version: found.version, page: found.trackViewUrl)
}

/// Asks the store of Apple what it has under the name of this app, which it answers with nothing until the
/// app is published. Nothing of the person or of the server goes along.
public func lookUpStore(bundle: String, country: String?) async -> StoreApp? {
    var asked = URLComponents(string: "https://itunes.apple.com/lookup")
    asked?.queryItems =
        [URLQueryItem(name: "bundleId", value: bundle)]
        + (country.map { [URLQueryItem(name: "country", value: $0)] } ?? [])
    guard let url = asked?.url else { return nil }
    let session = URLSession(configuration: .apart(patienceSeconds))
    defer { session.finishTasksAndInvalidate() }
    guard let reply = try? await session.data(for: URLRequest(url: url)) else { return nil }
    return storeApp(in: reply.0)
}

/// One thing a version brought, in the words it was released with.
public struct ChangeNote: Sendable, Equatable, Codable {
    @Lenient public var icon: String = ""
    public var title: String
    @Lenient public var text: String = ""
}

private struct Changes: Sendable, Equatable, Codable {
    @Lenient var pt: [ChangeNote] = []
    @Lenient var en: [ChangeNote] = []
}

/// What the server says of the version it hands to the apps (crates/server/src/updating/apk.rs).
public struct ServerOffer: Sendable, Equatable, Codable {
    public var version: String
    /// A later version of the server that it knows of.
    public var newer: String?
    private var changes: Changes?

    /// In the language of the person, or in the other: words in one are better than none.
    public func notes(in language: String) -> [ChangeNote] {
        let (pt, en) = (changes?.pt ?? [], changes?.en ?? [])
        let (first, other) = language.hasPrefix("pt") ? (pt, en) : (en, pt)
        return first.isEmpty ? other : first
    }
}

func serverOffer(in data: Data) -> ServerOffer? {
    try? JSONDecoder().decode(ServerOffer.self, from: data)
}
