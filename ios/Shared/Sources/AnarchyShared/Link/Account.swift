// The site of the accounts, as the apps speak to it (docs/line.md): JSON over HTTPS, no cookies, and a
// token in the place of the password, which goes there once and is never kept.
import Foundation

#if canImport(FoundationNetworking)
    import FoundationNetworking
#endif

let patienceSeconds = 20.0

/// The port of the site where the usual one is of other sites.
private let otherPort = 4443

/// A computer of the account. `address` is `https://name`, with the port when it is not 443.
public struct Computer: Decodable, Sendable, Equatable {
    public var id: Int64
    public var label: String
    public var address: String
    @Lenient public var online: Bool
    /// When it was last there, in milliseconds since 1970.
    public var seenAt: Int64?
}

public enum Why: Sendable, Equatable {
    case wrong, unverified, tooMany, signedOut, away, closed, offline
}

/// Why the site did not do what was asked.
public struct Refusing: Error, Sendable, Equatable {
    public let why: Why
    /// Seconds to wait, when there were too many tries.
    public let wait: Int

    public init(_ why: Why, wait: Int = 0) {
        self.why = why
        self.wait = wait
    }
}

/// What the page the server sent asks the account to confirm: `…/confirm#<ticket>.<what>`.
public func askedOf(_ page: String) -> String? {
    guard let at = page.range(of: "/confirm#") else { return nil }
    let parts = page[at.upperBound...].split(separator: ".", omittingEmptySubsequences: false)
    return parts.count > 1 && !parts[1].isEmpty ? String(parts[1]) : nil
}

public actor Account {
    /// A request and its answer, or nothing when it never got there. A test answers by itself.
    public typealias Send = @Sendable (URLRequest) async -> (status: Int, body: Data)?

    private let site: String
    private let device: String
    private let found: @Sendable (String) -> Void
    private let send: Send
    private let places: [String]
    private var answered: String?

    /// `site` is `https://<domain>`, where nothing is typed: the port is found. `before` is where it last
    /// answered, and `found` keeps where it does now.
    public init(
        site: String, before: String? = nil, device: String, found: @escaping @Sendable (String) -> Void = { _ in },
        send: @escaping Send = overHTTP()
    ) {
        self.site = site
        self.device = device
        self.found = found
        self.send = send
        let all = site.hasPrefix("https://") ? [site, "\(site):\(otherPort)"] : [site]
        places = all.filter { $0 == before } + all.filter { $0 != before }
    }

    /// Where the accounts are: the pages of the site are opened there.
    public var at: String { answered ?? places[0] }

    public func signIn(_ email: String, _ password: String) async -> Result<String, Refusing> {
        let fields: [String: Value] = [
            "email": .text(email.trimmingCharacters(in: .whitespacesAndNewlines)), "password": .text(password),
            "device": .text(device),
        ]
        return await ask("/api/app/sign-in", nil, fields) { $0["token"]?.string }
    }

    public func signOut(_ token: String) async {
        _ = await ask("/api/app/sign-out", token, [:]) { _ in true }
    }

    public func computers(_ token: String) async -> Result<[Computer], Refusing> {
        let encrypted = site.hasPrefix("https://")
        return await ask("/api/app/computers", token) { answer in
            guard let listed = answer["computers"], let data = try? JSONEncoder().encode(listed),
                let computers = try? JSONDecoder().decode([Computer].self, from: data)
            else { return nil }
            // The ticket and the cookie go nowhere unencrypted, whatever the list says.
            return computers.filter { !encrypted || $0.address.hasPrefix("https://") }
        }
    }

    public func ticket(_ token: String, computer: Int64) async -> Result<String, Refusing> {
        await ask("/api/app/ticket", token, ["id": .number(computer)]) { $0["ticket"]?.string }
    }

    /// Says with the password that it is them, for what a home asked as `of`. Good for a minute.
    public func confirm(_ token: String, computer: Int64, password: String, of asked: String) async
        -> Result<String, Refusing>
    {
        let fields: [String: Value] = ["id": .number(computer), "password": .text(password), "of": .text(asked)]
        return await ask("/api/app/confirm", token, fields) { $0["confirmation"]?.string }
    }

    /// The first asking sends the e-mail. The ticket comes once the person said it is them.
    public func sure(_ token: String, computer: Int64) async -> Result<String?, Refusing> {
        await ask("/api/app/sure", token, ["id": .number(computer)]) { answer -> String?? in
            if let ticket = answer["ticket"]?.string { return .some(ticket) }
            return answer["waits"]?.isYes == true ? .some(nil) : nil
        }
    }

    private func ask<Answer: Sendable>(
        _ path: String, _ token: String?, _ body: [String: Value]? = nil,
        read: @Sendable ([String: Value]) -> Answer?
    ) async -> Result<Answer, Refusing> {
        // The password goes only where the service was seen to answer.
        var place = answered
        if place == nil { place = await find() }
        guard let place, var request = request(place + path) else { return .failure(Refusing(.offline)) }
        if let token { request.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization") }
        if let body {
            request.httpMethod = "POST"
            request.setValue("application/json", forHTTPHeaderField: "Content-Type")
            request.httpBody = Data(json(body).utf8)
        }
        guard let reply = await said(to: request) else {
            answered = nil
            return .failure(Refusing(.offline))
        }
        let (status, answer) = reply
        guard (200...299).contains(status) else { return .failure(refusal(status, answer)) }
        return read(answer).map { .success($0) } ?? .failure(Refusing(.offline))
    }

    private func refusal(_ status: Int, _ answer: [String: Value]) -> Refusing {
        let why: Why =
            switch answer["error"]?.string {
            case "wrong": .wrong
            case "unverified": .unverified
            case "tooMany": .tooMany
            // Signed out, or the computer is no longer of the account.
            case "ended": status == 401 ? .signedOut : .away
            case "away": .away
            case "blocked", "unpaid": .closed
            default: .offline
            }
        let wait = if case .number(let seconds)? = answer["retryAfter"] { Int(seconds) } else { 0 }
        return Refusing(why, wait: wait)
    }

    /// The first of the places where what answers is the service, asked without saying who asks.
    private func find() async -> String? {
        for place in places {
            guard let request = request("\(place)/api/app/computers"), let answer = await said(to: request)?.1,
                answer["error"] != nil || answer["computers"] != nil
            else { continue }
            answered = place
            found(place)
            return place
        }
        return nil
    }

    private func request(_ url: String) -> URLRequest? {
        URL(string: url).map { URLRequest(url: $0) }
    }

    /// The status and what was answered, or nothing when nobody answered in JSON.
    private func said(to request: URLRequest) async -> (Int, [String: Value])? {
        guard let (status, data) = await send(request) else { return nil }
        if let answer = try? JSONDecoder().decode(Value.self, from: data), case .object(let fields) = answer {
            return (status, fields)
        }
        return status == 204 ? (status, [:]) : nil
    }

    public static func overHTTP() -> Send {
        let session = URLSession(configuration: .apart(patienceSeconds), delegate: Stays(), delegateQueue: nil)
        return { request in
            guard let reply = try? await session.data(for: request),
                let status = (reply.1 as? HTTPURLResponse)?.statusCode
            else { return nil }
            return (status, reply.0)
        }
    }
}
