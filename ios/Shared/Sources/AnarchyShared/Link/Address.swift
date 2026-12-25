// The address of the server, as the person typed it or a code showed it.
import Foundation

public enum Address: Equatable, Sendable {
    case good(Place)
    /// Over http and not of the house: whatever is sent there could be read on the way.
    case open
    case bad
}

/// `origin` as a browser says it, and `path` with its query, for the link of a pairing.
public struct Place: Equatable, Sendable {
    public var origin: String
    public var path: String

    public init(origin: String, path: String) {
        self.origin = origin
        self.path = path
    }
}

/// Without a scheme, an address of the house is taken as http and any other as https.
public func address(of written: String) -> Address {
    let text = written.trimmingCharacters(in: .whitespacesAndNewlines)
    let whole = text.contains("://") ? text : "//\(text)"
    guard let parts = URLComponents(string: whole), let named = parts.host else { return .bad }
    let host = named.lowercased().trimmingCharacters(in: CharacterSet(charactersIn: "[]"))
    // The system would rather write a space as %20 than say there is no such address.
    let allowed = { (one: Character) in one.isASCII && (one.isLetter || one.isNumber || "-.:".contains(one)) }
    guard !host.isEmpty, host.allSatisfy(allowed) else { return .bad }
    let scheme = parts.scheme?.lowercased() ?? (isOfTheHouse(host) ? "http" : "https")
    guard parts.user == nil, parts.password == nil, scheme == "http" || scheme == "https" else { return .bad }
    if scheme == "http" && !isOfTheHouse(host) { return .open }
    let shown = host.contains(":") ? "[\(host)]" : host
    let port = parts.port.map { ":\($0)" } ?? ""
    let query = parts.percentEncodedQuery.map { "?\($0)" } ?? ""
    return .good(Place(origin: "\(scheme)://\(shown)\(port)", path: parts.percentEncodedPath + query))
}

private let privateSix = ["fc", "fd", "fe8", "fe9", "fea", "feb"]

/// The private ranges, `.local` and this machine: what never leaves the house.
func isOfTheHouse(_ host: String) -> Bool {
    if host == "localhost" || host.hasSuffix(".local") || host == "::1" { return true }
    if host.contains(":") { return privateSix.contains { host.hasPrefix($0) } }
    let parts = host.split(separator: ".", omittingEmptySubsequences: false).map { UInt8($0) }
    guard parts.count == 4, let first = parts[0], let second = parts[1], parts[2] != nil, parts[3] != nil else {
        return false
    }
    return first == 10 || first == 127 || (first == 192 && second == 168)
        || (first == 172 && (16...31).contains(second))
}

/// Whether what a code showed is the link of "Entrar em outro aparelho". Anything else is not followed.
public func isPairing(_ text: String) -> Bool {
    text.contains("/enter?")
}
