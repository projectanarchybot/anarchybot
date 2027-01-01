// Coming in through the account, against a site and a home imitated here.
import Foundation
import Testing

@testable import AnarchyShared

#if canImport(FoundationNetworking)
    import FoundationNetworking
#endif

private let patience = Duration.seconds(10)
private let quick = Pauses(door: .milliseconds(20), mail: .milliseconds(40), list: .milliseconds(20))
private let home = "https://casa.exemplo.com"

private struct Unmet: Error, CustomStringConvertible {
    let what: String
    var description: String { "waited in vain for \(what)" }
}

/// A site that answers without a network: a status and what is said, or nothing as who is not there.
private final class Site: @unchecked Sendable {
    private let lock = NSLock()
    private var said: [(url: String, body: String)] = []
    private var counted = 1
    private var confirmed = false

    var computers: Int {
        get { lock.withLock { counted } }
        set { lock.withLock { counted = newValue } }
    }

    /// Whether the person said in the e-mail that it is them.
    var mailed: Bool {
        get { lock.withLock { confirmed } }
        set { lock.withLock { confirmed = newValue } }
    }

    var asked: [(url: String, body: String)] { lock.withLock { said } }

    func answer(_ request: URLRequest) -> (status: Int, body: Data)? {
        let body = request.httpBody.map { String(decoding: $0, as: UTF8.self) } ?? ""
        lock.withLock { said.append((request.url?.absoluteString ?? "", body)) }
        let (status, text): (Int, String) =
            switch request.url?.path {
            case "/api/app/sign-in":
                body.contains("certa") ? (200, #"{"token":"t"}"#) : (403, #"{"error":"wrong"}"#)
            case "/api/app/computers": (200, listed())
            case "/api/app/ticket": (200, #"{"ticket":"first"}"#)
            case "/api/app/sure": (200, mailed ? #"{"ticket":"sure"}"# : #"{"waits":true}"#)
            default: (200, "{}")
            }
        return (status, Data(text.utf8))
    }

    private func listed() -> String {
        let one = #"{"id":1,"label":"Casa","address":"\#(home)","online":true,"house":"192.168.0.2:443"}"#
        let two = #"{"id":2,"label":"Loja","address":"\#(home)","online":false,"seenAt":0}"#
        return #"{"computers":[\#(computers > 1 ? "\(one),\(two)" : one)]}"#
    }
}

/// The door of a home: lets in who brings the ticket that says the person said it is them.
private final class Home: Arrivals, @unchecked Sendable {
    private let lock = NSLock()
    private var how = "waiting"

    var arrival: String {
        get { lock.withLock { how } }
        set { lock.withLock { how = newValue } }
    }

    private func standing(_ server: Server, held: String?, ticket: String) -> Standing {
        if ticket == "sure" {
            var entered = server
            entered.cookie = "__Host-anarchy-casa=ok"
            return .entered(entered)
        }
        let body = Data(#"{"arrival":"\#(arrival)","computer":"Casa","sure":"there"}"#.utf8)
        return standingAt(
            status: 401, cookies: "__Host-anarchy-arrival-casa=1; Path=/; Secure", body: body, server: server,
            held: held)
    }

    func arrive(_ server: Server, ticket: String) async -> Standing { standing(server, held: nil, ticket: ticket) }
    func stands(_ server: Server, held: String) async -> Standing { standing(server, held: held, ticket: "") }
}

private final class Safe: Vault, @unchecked Sendable {
    private let lock = NSLock()
    private var held: Signed?

    func signed() -> Signed? { lock.withLock { held } }
    func sign(_ signed: Signed?) { lock.withLock { held = signed } }
}

@MainActor
private final class Walk {
    let site = Site()
    let door = Home()
    let safe = Safe()
    var entered: [Server] = []
    private(set) lazy var signing = SigningIn(
        account: Account(site: "http://site.test", device: "iPhone", send: { [site] in site.answer($0) }),
        vault: safe, door: { [door] _ in door }, pauses: quick,
        enter: { [unowned self] server in entered.append(server) })

    func reached(_ what: String, _ holds: (SigningStep) -> Bool) async throws -> SigningStep {
        let end = ContinuousClock.now + patience
        while ContinuousClock.now < end {
            if holds(signing.step) { return signing.step }
            try await Task.sleep(for: .milliseconds(5))
        }
        throw Unmet(what: "\(what); at \(signing.step)")
    }

    func waiting() async throws -> SigningStep {
        try await reached("the wait") { if case .waiting = $0 { true } else { false } }
    }

    /// The list, with nothing being opened.
    func list() async throws -> [Computer] {
        let step = try await reached("the list") { if case .choose(_, nil, _) = $0 { true } else { false } }
        guard case .choose(let computers, _, _) = step else { return [] }
        return computers
    }

    func form(with problem: Problem) async throws -> SigningStep {
        try await reached("the form with \(problem)") {
            if case .form(_, let found, _) = $0 { found == problem } else { false }
        }
    }
}

@MainActor
@Test func aWrongPasswordIsSaidAndNothingIsKept() async throws {
    let walk = Walk()
    walk.signing.signIn("marina@exemplo.com", "errada")
    let form = try await walk.form(with: .failed(.wrong, wait: 0))
    #expect(form == .form(email: "marina@exemplo.com", problem: .failed(.wrong, wait: 0)))
    #expect(walk.safe.signed() == nil)
}

@MainActor
@Test func theOnlyServerOpensByItselfAndTheEmailLetsIn() async throws {
    let walk = Walk()
    walk.signing.signIn(" marina@exemplo.com ", "certa")
    #expect(try await walk.waiting() == .waiting(computer: "Casa", email: "marina@exemplo.com", byMail: true))
    walk.site.mailed = true
    _ = try await walk.reached("the form again") { if case .form = $0 { true } else { false } }
    let server = try #require(walk.entered.first)
    #expect(server.cookie == "__Host-anarchy-casa=ok")
    #expect(server.computer == 1)
    #expect(server.label == "Casa")
    // The token is what is kept, and the password went to one place, once.
    #expect(walk.safe.signed() == Signed(token: "t", email: "marina@exemplo.com"))
    #expect(walk.site.asked.filter { $0.body.contains("certa") }.count == 1)
    #expect(walk.entered.count == 1)
}

@MainActor
@Test func withTwoTheListShowsAndCancelGoesBackToItWithNobodyEntering() async throws {
    let walk = Walk()
    walk.site.computers = 2
    walk.signing.signIn("marina@exemplo.com", "certa")
    let computers = try await walk.list()
    #expect(computers.map(\.label) == ["Casa", "Loja"])
    walk.signing.choose(try #require(computers.first))
    _ = try await walk.waiting()
    walk.signing.cancel()
    _ = try await walk.list()
    #expect(walk.safe.signed()?.token == "t")
    // The wait that was given up must not let in afterwards.
    walk.site.mailed = true
    try await Task.sleep(for: .milliseconds(200))
    #expect(walk.entered.isEmpty)
}

@MainActor
@Test func aRefusalGoesBackToThePasswordAndLetsGoOfTheAccount() async throws {
    let walk = Walk()
    walk.door.arrival = "refused"
    walk.signing.signIn("marina@exemplo.com", "certa")
    _ = try await walk.form(with: .refused)
    #expect(walk.safe.signed() == nil)
    #expect(walk.entered.isEmpty)
}

@MainActor
@Test func cancellingTheOnlyServerLeavesTheAccount() async throws {
    let walk = Walk()
    walk.signing.signIn("marina@exemplo.com", "certa")
    _ = try await walk.waiting()
    walk.signing.cancel()
    #expect(walk.signing.step == .form(email: "marina@exemplo.com"))
    #expect(walk.safe.signed() == nil)
    let end = ContinuousClock.now + patience
    while !walk.site.asked.contains(where: { $0.url.hasSuffix("/api/app/sign-out") }) {
        try #require(ContinuousClock.now < end, "the account was never told")
        try await Task.sleep(for: .milliseconds(5))
    }
}

@Test func theSiteIsFoundAtItsOtherPortAndKept() async {
    final class Seen: @unchecked Sendable {
        let lock = NSLock()
        var asked: [(url: String, body: String)] = []
        var found: [String] = []
    }
    let seen = Seen()
    let account = Account(
        site: "https://site.test", device: "iPhone",
        found: { place in seen.lock.withLock { seen.found.append(place) } },
        send: { request in
            let url = request.url?.absoluteString ?? ""
            let body = request.httpBody.map { String(decoding: $0, as: UTF8.self) } ?? ""
            seen.lock.withLock { seen.asked.append((url, body)) }
            return request.url?.port == 4443 ? (401, Data(#"{"error":"ended"}"#.utf8)) : nil
        })
    let said = await account.signIn("marina@exemplo.com", "certa")
    #expect(said == .failure(Refusing(.signedOut)))
    #expect(seen.found == ["https://site.test:4443"])
    #expect(await account.at == "https://site.test:4443")
    // Where nobody answers as the service, the password never goes.
    let carried = seen.asked.filter { $0.body.contains("certa") }.map(\.url)
    #expect(carried == ["https://site.test:4443/api/app/sign-in"])
}

@Test func theOneThatAnsweredBeforeIsAskedFirstAndPlainAddressesAreNotOfAnEncryptedService() async {
    final class Seen: @unchecked Sendable {
        let lock = NSLock()
        var asked: [String] = []
    }
    let seen = Seen()
    let account = Account(
        site: "https://site.test", before: "https://site.test:4443", device: "iPhone",
        send: { request in
            seen.lock.withLock { seen.asked.append(request.url?.absoluteString ?? "") }
            return (200, Data(#"{"computers":[{"id":1,"label":"Casa","address":"http://casa.test"}]}"#.utf8))
        })
    #expect(await account.computers("t") == .success([]))
    #expect(seen.asked.first == "https://site.test:4443/api/app/computers")
}

@Test func theRefusalsOfTheSiteAreToldApartAndAPageIsNotAnAnswer() async {
    func said(_ status: Int, _ body: String) async -> Result<String, Refusing> {
        let account = Account(site: "http://site.test", device: "iPhone", send: { _ in (status, Data(body.utf8)) })
        return await account.signIn("marina@exemplo.com", "certa")
    }
    #expect(await said(403, #"{"error":"unverified"}"#) == .failure(Refusing(.unverified)))
    #expect(await said(429, #"{"error":"tooMany","retryAfter":30}"#) == .failure(Refusing(.tooMany, wait: 30)))
    #expect(await said(404, #"{"error":"ended"}"#) == .failure(Refusing(.away)))
    #expect(await said(402, #"{"error":"unpaid"}"#) == .failure(Refusing(.closed)))
    // What a hotel puts in the way of the network.
    #expect(await said(200, "<html>sign in to this network</html>") == .failure(Refusing(.offline)))
}

@Test func theDoorTellsTheDeviceFromWhoStillWaits() {
    let server = Server(origin: home, cookie: "", computer: 1, label: "Casa")
    // By the account both cookies come in one line: the arrival being cleared and the device.
    let both = "__Host-anarchy-arrival-s=; Max-Age=0; Expires=Thu, 01 Jan 1970 00:00:00 GMT, __Host-anarchy-s=k; Path=/"
    var entered = server
    entered.cookie = "__Host-anarchy-s=k"
    #expect(standingAt(status: 204, cookies: both, body: Data(), server: server, held: nil) == .entered(entered))

    let waits = Data(#"{"arrival":"waiting","computer":"Casa"}"#.utf8)
    #expect(
        standingAt(status: 401, cookies: "anarchy-arrival-s=1", body: waits, server: server, held: nil)
            == .waits(held: "anarchy-arrival-s=1", computer: "Casa", byMail: false))
    // With nothing to prove who waits, there is no wait to go on with.
    #expect(standingAt(status: 401, cookies: nil, body: waits, server: server, held: nil) == .over)
    let none = Data(#"{"arrival":"none"}"#.utf8)
    #expect(standingAt(status: 401, cookies: nil, body: none, server: server, held: "a=1") == .over)
    #expect(standingAt(status: 502, cookies: nil, body: Data(), server: server, held: "a=1") == .unreachable)
}

@Test func aServerOfTheAccountIsTheSameAtAnotherAddressAndOneKeptBeforeIsStillRead() throws {
    let atHome = Server(origin: "https://a.exemplo.com", cookie: "anarchy=a", computer: 3, label: "Casa")
    var moved = atHome
    moved.origin = "https://a.exemplo.com:4443"
    #expect(moved.key == atHome.key)
    let before = Data(#"{"origin":"http://127.0.0.1:1","cookie":"anarchy=a"}"#.utf8)
    #expect(try JSONDecoder().decode(Server.self, from: before).key == "http://127.0.0.1:1")
}

@Test func sinceWhenAComputerIsOffSaysTheHourTheDayBeforeOrTheDate() throws {
    var calendar = Calendar(identifier: .gregorian)
    calendar.timeZone = try #require(TimeZone(identifier: "America/Sao_Paulo"))
    let now = try #require(calendar.date(from: DateComponents(year: 2026, month: 3, day: 12, hour: 15)))
    let words = PtWords()
    func since(_ back: Double) -> String {
        words.since(Int64((now.timeIntervalSince1970 - back) * 1000), now: now, calendar: calendar)
    }
    #expect(since(3600) == "14:00")
    #expect(since(86_400) == words.app_account_yesterdayAt("15:00"))
    #expect(since(10 * 86_400) == "2 de março")
}
