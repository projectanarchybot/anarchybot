// Coming in, asking whether one is still in, and sending files: what goes apart from the socket.
import Foundation

#if canImport(FoundationNetworking)
    import FoundationNetworking
#endif

/// The server the app is in, and what proves it: the cookie the server gave.
public struct Server: Codable, Sendable, Equatable {
    public var origin: String
    public var cookie: String
    /// The print of a certificate of the server's own, which the person compared.
    public var print: String?

    public init(origin: String, cookie: String, print: String? = nil) {
        self.origin = origin
        self.cookie = cookie
        self.print = print
    }
}

public enum Knock: Sendable, Equatable {
    case entered(Server)
    case wrong
    case locked(seconds: Int)
    case unreachable
    /// The certificate is not one the system knows.
    case unknown(print: String)
}

private let codeRejected = 401
private let tooMany = 429
/// A connection that says nothing for this long is taken as gone.
private let quietSeconds = 60.0

public final class Door: Sendable {
    /// Said to the server, which lists the device by it.
    private let device: String
    private let print: String?
    private let session: URLSession

    public init(device: String, print: String? = nil) {
        self.device = device
        self.print = print
        let configuration = URLSessionConfiguration.ephemeral
        // The cookie of the entry is kept by the app, in the keychain, and nowhere else.
        configuration.httpShouldSetCookies = false
        configuration.httpCookieStorage = nil
        configuration.urlCache = nil
        configuration.timeoutIntervalForRequest = quietSeconds
        session = URLSession(configuration: configuration, delegate: Gate(pinned: print), delegateQueue: nil)
    }

    deinit {
        session.finishTasksAndInvalidate()
    }

    private func request(_ origin: String, _ path: String, cookie: String? = nil) -> URLRequest? {
        guard let url = URL(string: origin + path) else { return nil }
        var request = URLRequest(url: url)
        request.httpShouldHandleCookies = false
        request.setValue(device, forHTTPHeaderField: "User-Agent")
        request.setValue(origin, forHTTPHeaderField: "Origin")
        if let cookie {
            request.setValue(cookie, forHTTPHeaderField: "Cookie")
        }
        return request
    }

    /// With the six digits the program shows.
    public func enter(_ place: Place, code: String) async -> Knock {
        guard var knock = request(place.origin, "/session") else { return .unreachable }
        knock.httpMethod = "POST"
        knock.setValue("application/json", forHTTPHeaderField: "Content-Type")
        knock.httpBody = Data(json(["code": .text(code.filter(\.isNumber))]).utf8)
        return await answer(to: knock, at: place)
    }

    /// With the link of "Entrar em outro aparelho", which its drawing carries.
    public func follow(_ place: Place) async -> Knock {
        guard let knock = request(place.origin, place.path) else { return .unreachable }
        return await answer(to: knock, at: place)
    }

    private func answer(to knock: URLRequest, at place: Place) async -> Knock {
        do {
            let (_, response) = try await session.data(for: knock)
            guard let response = response as? HTTPURLResponse else { return .unreachable }
            if let cookie = cookie(of: response) {
                return .entered(Server(origin: place.origin, cookie: cookie, print: print))
            }
            switch response.statusCode {
            case codeRejected: return .wrong
            case tooMany:
                return .locked(seconds: response.value(forHTTPHeaderField: "Retry-After").flatMap { Int($0) } ?? 60)
            default: return .unreachable
            }
        } catch {
            guard print == nil, refusedCertificate(error), let shown = await certificatePrint(of: place.origin) else {
                return .unreachable
            }
            return .unknown(print: shown)
        }
    }

    private func cookie(of response: HTTPURLResponse) -> String? {
        let set = response.value(forHTTPHeaderField: "Set-Cookie")?.split(separator: ";").first.map(String.init)
        return set.flatMap { $0.hasPrefix("anarchy") ? $0 : nil }
    }

    /// Whether the server says this cookie is no longer good. Unreachable says nothing of it.
    func lockedOut(_ server: Server) async -> Bool {
        guard let asked = request(server.origin, "/session", cookie: server.cookie) else { return false }
        let response = try? await session.data(for: asked).1
        return (response as? HTTPURLResponse)?.statusCode == codeRejected
    }

    func socket(_ server: Server) -> URLSessionWebSocketTask? {
        // The same address, spoken as a socket: ws where it was http and wss where it was https.
        let origin = server.origin.hasPrefix("http") ? "ws" + server.origin.dropFirst(4) : server.origin
        guard var asked = request(server.origin, "/live", cookie: server.cookie),
            let url = URL(string: origin + "/live")
        else { return nil }
        asked.url = url
        return session.webSocketTask(with: asked)
    }

    /// A file of a conversation, read as it is sent. The status, or nothing when it never got there.
    func upload(_ server: Server, conversationId: String, name: String, file: URL) async -> Int? {
        var allowed = CharacterSet.urlQueryAllowed
        allowed.remove(charactersIn: "&=+?#")
        guard
            let conversation = conversationId.addingPercentEncoding(withAllowedCharacters: allowed),
            let named = name.addingPercentEncoding(withAllowedCharacters: allowed),
            var sent = request(
                server.origin, "/files?conversation=\(conversation)&name=\(named)", cookie: server.cookie)
        else { return nil }
        sent.httpMethod = "POST"
        let response = try? await session.upload(for: sent, fromFile: file).1
        return (response as? HTTPURLResponse)?.statusCode
    }
}
