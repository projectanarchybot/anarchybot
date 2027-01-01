// Coming in, asking whether one is still in, and sending files: what goes apart from the socket.
import Foundation

#if canImport(FoundationNetworking)
    import FoundationNetworking
#endif

/// The server the app is in, and what proves it: the cookie the server gave.
public struct Server: Codable, Sendable, Equatable {
    public var origin: String
    public var cookie: String
    /// The computer in the account, which says where it is when that changes.
    public var computer: Int64?
    /// What the person calls it there.
    public var label: String?

    public init(origin: String, cookie: String, computer: Int64? = nil, label: String? = nil) {
        self.origin = origin
        self.cookie = cookie
        self.computer = computer
        self.label = label
    }

    /// What says which server this is for what is kept on the device: the computer of the account stays the
    /// same when its name or its port changes.
    public var key: String { computer.map { "account:\($0)" } ?? origin }
}

/// How who came with a ticket of the account stands at the door of a home (docs/line.md).
public enum Standing: Sendable, Equatable {
    case entered(Server)
    /// `held` proves who waits. `byMail`: the site may be asked for the e-mail that lets them in.
    case waits(held: String, computer: String, byMail: Bool)
    case refused
    /// Nobody waits: the ticket was not good, or the wait is over.
    case over
    case unreachable
}

/// The door of a home, as who comes in through the account asks it. A test answers by itself.
public protocol Arrivals: Sendable {
    /// Brings the ticket of the account to the home, which says at once how its bearer stands.
    func arrive(_ server: Server, ticket: String) async -> Standing
    /// Asks again how who waits stands.
    func stands(_ server: Server, held: String) async -> Standing
}

private let enteredStatus = 204
private let codeRejected = 401
/// A connection that says nothing for this long is taken as gone.
private let quietSeconds = 60.0

extension URLSessionConfiguration {
    /// Nothing is kept by the system: cookies and tokens are kept by the app, in the keychain, and nowhere else.
    static func apart(_ patience: TimeInterval) -> URLSessionConfiguration {
        let configuration = URLSessionConfiguration.ephemeral
        configuration.httpShouldSetCookies = false
        configuration.httpCookieStorage = nil
        configuration.urlCache = nil
        configuration.timeoutIntervalForRequest = patience
        return configuration
    }
}

/// Nothing is followed to another address.
final class Stays: NSObject, URLSessionTaskDelegate {
    func urlSession(
        _: URLSession,
        task _: URLSessionTask,
        willPerformHTTPRedirection _: HTTPURLResponse,
        newRequest _: URLRequest,
        completionHandler: @escaping @Sendable (URLRequest?) -> Void
    ) {
        completionHandler(nil)
    }
}

/// The cookies of a server among what one line of `Set-Cookie` says, several of them told apart by commas,
/// which dates have too.
private func ours(_ header: String?) -> [String] {
    (header ?? "").split { $0 == ";" || $0 == "," }.map { $0.trimmingCharacters(in: .whitespaces) }.filter {
        ($0.hasPrefix("anarchy") || $0.hasPrefix("__Host-anarchy")) && $0.contains("=") && !$0.hasSuffix("=")
    }
}

func standingAt(status: Int, cookies: String?, body: Data, server: Server, held: String?) -> Standing {
    let named = ours(cookies)
    // By the account the cookie of the device comes beside that of the arrival, being cleared.
    if status == enteredStatus, let cookie = named.first(where: { !$0.contains("-arrival-") }) {
        var entered = server
        entered.cookie = cookie
        return .entered(entered)
    }
    guard status == codeRejected else { return .unreachable }
    let said = try? JSONDecoder().decode(Value.self, from: body)
    switch said?["arrival"]?.string {
    case "refused": return .refused
    case "waiting":
        guard let held = named.first(where: { $0.contains("-arrival-") }) ?? held else { return .over }
        return .waits(held: held, computer: said?["computer"]?.string ?? "", byMail: said?["sure"] != nil)
    case "none": return .over
    default: return .unreachable
    }
}

public final class Door: Sendable, Arrivals {
    /// Said to the server, which lists the device by it.
    private let device: String
    private let session: URLSession

    public init(device: String) {
        self.device = device
        session = URLSession(configuration: .apart(quietSeconds), delegate: Stays(), delegateQueue: nil)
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

    public func arrive(_ server: Server, ticket: String) async -> Standing {
        guard var asked = request(server.origin, "/enter") else { return .unreachable }
        asked.httpMethod = "POST"
        asked.setValue("application/json", forHTTPHeaderField: "Content-Type")
        asked.httpBody = Data(json(["ticket": .text(ticket)]).utf8)
        return await standing(asked, server, held: nil)
    }

    public func stands(_ server: Server, held: String) async -> Standing {
        guard let asked = request(server.origin, "/session", cookie: held) else { return .unreachable }
        return await standing(asked, server, held: held)
    }

    private func standing(_ asked: URLRequest, _ server: Server, held: String?) async -> Standing {
        guard let reply = try? await session.data(for: asked), let response = reply.1 as? HTTPURLResponse
        else { return .unreachable }
        return standingAt(
            status: response.statusCode, cookies: response.value(forHTTPHeaderField: "Set-Cookie"), body: reply.0,
            server: server, held: held)
    }

    /// Asks the server to update itself, by the one way that never changes (`/program/update`).
    func askUpdate(_ server: Server) async -> Int? {
        guard var asked = request(server.origin, "/program/update", cookie: server.cookie) else { return nil }
        asked.httpMethod = "POST"
        let response = try? await session.data(for: asked).1
        return (response as? HTTPURLResponse)?.statusCode
    }

    /// What the server says of the version it hands to the apps, when it says anything.
    func offer(_ server: Server) async -> ServerOffer? {
        guard let asked = request(server.origin, "/app/android", cookie: server.cookie),
            let reply = try? await session.data(for: asked),
            (reply.1 as? HTTPURLResponse)?.statusCode == 200
        else { return nil }
        return serverOffer(in: reply.0)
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
        await post(server, "/files", [("conversation", conversationId), ("name", name)], file)?.status
    }

    /// With what the server answers, which says what it was kept as.
    func keepDocument(_ server: Server, name: String, file: URL) async -> (status: Int, body: Data)? {
        await post(server, "/documents", [("name", name)], file)
    }

    /// A file of a skill that comes with a bot; the server answers with what it was kept as.
    func keepSkillFile(_ server: Server, name: String, file: URL) async -> (status: Int, body: Data)? {
        await post(server, "/skill-files", [("name", name)], file)
    }

    func keepBackground(_ server: Server, color: String, file: URL) async -> Int? {
        await post(server, "/background", [("color", color)], file)?.status
    }

    func hear(_ server: Server, file: URL, conversationId: String?, messageId: String?) async -> Heard? {
        var named = [("name", "gravacao.wav")]
        if let conversationId { named.append(("conversation", conversationId)) }
        if let messageId { named.append(("message", messageId)) }
        guard let answer = await post(server, "/hear", named, file), (200...201).contains(answer.status)
        else { return nil }
        return try? JSONDecoder().decode(Heard.self, from: answer.body)
    }

    #if !canImport(FoundationNetworking)
        func stream(_ server: Server, path: String) async -> URLSession.AsyncBytes? {
            guard let asked = request(server.origin, path, cookie: server.cookie),
                let (bytes, response) = try? await session.bytes(for: asked),
                (response as? HTTPURLResponse)?.statusCode == 200
            else { return nil }
            return bytes
        }
    #endif

    private func post(_ server: Server, _ path: String, _ asked: [(String, String)], _ file: URL) async -> (
        status: Int, body: Data
    )? {
        var allowed = CharacterSet.urlQueryAllowed
        allowed.remove(charactersIn: "&=+?#")
        let query = asked.compactMap { name, value in
            value.addingPercentEncoding(withAllowedCharacters: allowed).map { "\(name)=\($0)" }
        }
        guard query.count == asked.count,
            var sent = request(server.origin, "\(path)?\(query.joined(separator: "&"))", cookie: server.cookie)
        else { return nil }
        sent.httpMethod = "POST"
        guard let (body, response) = try? await session.upload(for: sent, fromFile: file),
            let status = (response as? HTTPURLResponse)?.statusCode
        else { return nil }
        return (status, body)
    }

    func bytes(_ server: Server, path: String) async -> Data? {
        guard let asked = request(server.origin, path, cookie: server.cookie),
            let (brought, response) = try? await session.data(for: asked),
            (response as? HTTPURLResponse)?.statusCode == 200
        else { return nil }
        return brought
    }

    func download(_ server: Server, path: String, into file: URL) async -> Bool {
        guard let brought = await bytes(server, path: path) else { return false }
        return (try? brought.write(to: file, options: .atomic)) != nil
    }

    /// Where the server's way out to a provider leads, which only who is in may ask. It is said to be of the
    /// app, so that the way back comes to it.
    func wayOut(_ server: Server, path: String) async -> URL? {
        guard let asked = request(server.origin, "\(path)&app=1", cookie: server.cookie),
            let response = try? await session.data(for: asked).1 as? HTTPURLResponse
        else { return nil }
        return response.value(forHTTPHeaderField: "Location").flatMap(URL.init(string:))
    }
}
