// Coming in through the account, from the password to the server: what the screens show of it. It lives
// with the process, so that turning the telephone or looking at the e-mail loses nothing, and the token is
// kept, so that neither does the app being closed.
import Foundation
import Observation

/// The account the app is signed in to: the token, never the password.
public struct Signed: Codable, Sendable, Equatable {
    public var token: String
    public var email: String

    public init(token: String, email: String) {
        self.token = token
        self.email = email
    }
}

/// What the app keeps of the account.
public protocol Vault: Sendable {
    func signed() -> Signed?
    func sign(_ signed: Signed?)
}

public enum Problem: Sendable, Equatable {
    case failed(Why, wait: Int)
    /// On a device already in, the answer was that this was not the person.
    case refused
    /// The wait ended with no answer.
    case over

    init(_ refusing: Refusing) {
        self = .failed(refusing.why, wait: refusing.wait)
    }
}

public enum SigningStep: Sendable, Equatable {
    /// The e-mail and the password.
    case form(email: String = "", problem: Problem? = nil, busy: Bool = false)
    /// Signed in, and the computers are being asked for, or one is being gone into.
    case looking
    /// More than one computer, none yet, or one that is off. `opening` is the one being opened.
    case choose(computers: [Computer], opening: Int64? = nil, problem: Problem? = nil)
    /// Waiting for the person to say it is them, in the e-mail (`byMail`) or on a device already in.
    case waiting(computer: String, email: String, byMail: Bool)
}

/// How often the home is asked, how often the site, and how often the computers.
public struct Pauses: Sendable {
    var door: Duration
    var mail: Duration
    var list: Duration

    public init(door: Duration = .seconds(2), mail: Duration = .seconds(5), list: Duration = .seconds(5)) {
        self.door = door
        self.mail = mail
        self.list = list
    }
}

@MainActor @Observable
public final class SigningIn {
    public private(set) var step = SigningStep.form()

    private let account: Account
    private let vault: any Vault
    private let door: @MainActor (Server) -> any Arrivals
    private let enter: @MainActor (Server) async -> Void
    private let pauses: Pauses
    @ObservationIgnored private var job: Task<Void, Never>?
    @ObservationIgnored private var jobs = 0
    @ObservationIgnored private var computers: [Computer] = []

    public init(
        account: Account, vault: any Vault, door: @escaping @MainActor (Server) -> any Arrivals,
        pauses: Pauses = Pauses(), enter: @escaping @MainActor (Server) async -> Void
    ) {
        self.account = account
        self.vault = vault
        self.door = door
        self.pauses = pauses
        self.enter = enter
    }

    /// Whoever signed in before and did not get to a server goes on from where they were.
    public func resume() {
        if vault.signed() == nil || job != nil { return }
        work { await $0.look() }
    }

    /// The server no longer knows this device: the account of before is let go of, unless one is coming in.
    public func expired() {
        if job == nil { vault.sign(nil) }
    }

    public func signIn(_ email: String, _ password: String) {
        let email = email.trimmingCharacters(in: .whitespacesAndNewlines)
        step = .form(email: email, busy: true)
        work { signing in
            let said = await signing.account.signIn(email, password)
            guard !Task.isCancelled else { return }
            switch said {
            case .success(let token):
                signing.vault.sign(Signed(token: token, email: email))
                await signing.look()
            case .failure(let refusing):
                signing.step = .form(email: email, problem: Problem(refusing))
            }
        }
    }

    public func choose(_ computer: Computer) {
        guard case .choose(let listed, nil, _) = step else { return }
        step = .choose(computers: listed, opening: computer.id)
        work { await $0.open(computer, of: listed) }
    }

    /// "Cancelar" of the wait: back to the computers, or out of the account when there is no choice to make.
    public func cancel() {
        let signed = vault.signed()
        if computers.count > 1 {
            step = .looking
            work { await $0.look() }
        } else {
            forget()
            step = .form(email: signed?.email ?? "")
            if let signed {
                Task { [account] in await account.signOut(signed.token) }
            }
        }
    }

    /// The person left the server or was put out of it: nothing of the account stays.
    public func forget() {
        job?.cancel()
        job = nil
        computers = []
        vault.sign(nil)
        step = .form()
    }

    private func work(_ deed: @escaping @MainActor (SigningIn) async -> Void) {
        job?.cancel()
        jobs += 1
        let mine = jobs
        job = Task {
            await deed(self)
            if mine == jobs { job = nil }
        }
    }

    /// Whether this work goes on after waiting: one that was given up does nothing more.
    private func paused(_ time: Duration) async -> Bool {
        (try? await Task.sleep(for: time)) != nil && !Task.isCancelled
    }

    /// Asks for the computers until there is one to open or the person chooses: a single one that is on opens
    /// by itself, and what is off or missing shows up as it comes.
    private func look(_ problem: Problem? = nil) async {
        if case .choose = step {} else { step = .looking }
        var seen = problem
        repeat {
            guard let signed = vault.signed() else { return }
            let said = await account.computers(signed.token)
            guard !Task.isCancelled else { return }
            switch said {
            case .success(let listed):
                computers = listed
                let only = listed.count == 1 ? listed.first : nil
                if let only, only.online, seen == nil {
                    return await open(only, of: listed)
                }
                step = .choose(computers: listed, problem: seen)
                // What was said stays on the screen; the next list opens by itself again.
                if only?.online != true { seen = nil }
            case .failure(let refusing):
                if refusing.why == .signedOut { return signedOut() }
                step = .choose(computers: computers, problem: Problem(refusing))
            }
        } while await paused(pauses.list)
    }

    private func open(_ computer: Computer, of listed: [Computer]) async {
        computers = listed
        guard let signed = vault.signed() else { return }
        let server = Server(origin: computer.address, cookie: "", computer: computer.id, label: computer.label)
        let door = door(server)
        let said = await account.ticket(signed.token, computer: computer.id)
        guard !Task.isCancelled else { return }
        let ticket: String
        switch said {
        case .success(let given): ticket = given
        case .failure(let refusing):
            if refusing.why == .signedOut { return signedOut() }
            return await back(Problem(refusing))
        }
        var standing = await door.arrive(server, ticket: ticket)
        var mailAt = Duration.zero
        var waited = Duration.zero
        while !Task.isCancelled {
            switch standing {
            case .entered(let server): return await entered(server)
            case .refused: return await back(.refused)
            case .over: return await back(.over)
            // Before anything was heard from the home, there is no wait to go on with.
            case .unreachable: return await back(.failed(.away, wait: 0))
            case .waits(let held, let name, let byMail):
                step = .waiting(computer: name.isEmpty ? computer.label : name, email: signed.email, byMail: byMail)
                if byMail && waited >= mailAt {
                    mailAt = waited + pauses.mail
                    let sure = await account.sure(signed.token, computer: computer.id)
                    guard !Task.isCancelled else { return }
                    if case .success(let given?) = sure {
                        if case .entered(let server) = await door.arrive(server, ticket: given) {
                            return await entered(server)
                        }
                    }
                }
                guard await paused(pauses.door) else { return }
                waited += pauses.door
                // A home not reached for a moment is asked again; the wait ends there by itself.
                let next = await door.stands(server, held: held)
                if next != .unreachable { standing = next }
            }
        }
    }

    private func entered(_ server: Server) async {
        guard !Task.isCancelled else { return }
        step = .looking
        await enter(server)
        step = .form()
    }

    private func back(_ problem: Problem) async {
        guard !Task.isCancelled else { return }
        // Whoever was said not to be the person starts over, from the password.
        if problem == .refused {
            let email = vault.signed()?.email ?? ""
            vault.sign(nil)
            computers = []
            step = .form(email: email, problem: problem)
        } else {
            step = .choose(computers: computers, problem: problem)
            await look(problem)
        }
    }

    private func signedOut() {
        let email = vault.signed()?.email ?? ""
        vault.sign(nil)
        step = .form(email: email, problem: .failed(.signedOut, wait: 0))
    }
}
