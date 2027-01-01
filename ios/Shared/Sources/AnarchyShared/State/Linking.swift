// From the touch on "Conectar" to the person back from the sign-in. It lives with the app, so that what was
// begun is still there when the person comes back to it.
import Foundation
import Observation

/// What linking asks of the server. A test answers by itself.
public protocol Linker: Sendable {
    /// What linking came to, or why it did not begin.
    func linkService(_ key: String, house: Bool) async -> (LinkedNext?, String?)
    /// The page of the provider the server's way out leads to, or nothing when it did not say one.
    func signInPage(_ path: String) async -> URL?
    /// Why the sign-in was not taken, or nothing when it was.
    func finishSignIn(_ link: URL) async -> String?
    func readStore() async
}

public enum LinkingStep: Sendable, Equatable {
    case idle, busy
    /// The sign-in is open; `slow` once it took long enough to offer beginning again.
    case waiting, slow
    /// The person closed the sign-in.
    case closed
    case unwelcome, atTheComputer
}

public enum LinkingFailure: Sendable, Equatable {
    case refused(String)
    case unreachable
}

@MainActor @Observable
public final class Linking {
    /// The key of the service whose sheet is open.
    public private(set) var opened: String?
    public private(set) var step = LinkingStep.idle
    public private(set) var failure: LinkingFailure?
    /// Grows with each beginning and each change of sheet: an answer of before is not shown.
    @ObservationIgnored private var turn = 0

    public init() {}

    public func open(_ key: String) {
        begin(opened: key)
    }

    public func close() {
        begin(opened: nil)
    }

    private func begin(opened key: String?) {
        turn += 1
        opened = key
        step = .idle
        failure = nil
    }

    /// The sign-in has been open for long. It can still come back.
    public func linger() {
        if step == .waiting { step = .slow }
    }

    /// Links what is open. `browse` shows a page and gives the way back, or nothing when it was closed.
    public func start(_ server: any Linker, house: Bool, browse: @MainActor (URL) async -> URL?) async {
        guard let key = opened, step != .busy, step != .waiting else { return }
        turn += 1
        let mine = turn
        step = .busy
        failure = nil
        let (next, reason) = await server.linkService(key, house: house)
        guard mine == turn else { return }
        guard let next else { return end(.refused(reason ?? "server")) }
        switch next.state {
        case "unwelcome": step = .unwelcome
        case "atTheComputer": step = .atTheComputer
        case "visit": await visit(server, next.path, mine, browse)
        default:
            step = .idle
            await server.readStore()
        }
    }

    private func visit(_ server: any Linker, _ path: String, _ mine: Int, _ browse: @MainActor (URL) async -> URL?)
        async
    {
        let page = isWayOut(path) ? await server.signInPage(path) : nil
        guard mine == turn else { return }
        guard let page, ["https", "http"].contains(page.scheme) else { return end(.unreachable) }
        step = .waiting
        let back = await browse(page)
        guard mine == turn else { return }
        guard let back else {
            step = .closed
            return
        }
        step = .busy
        let reason = await server.finishSignIn(back)
        await server.readStore()
        guard mine == turn else { return }
        step = .idle
        failure = reason.map(LinkingFailure.refused)
    }

    private func end(_ how: LinkingFailure) {
        step = .idle
        failure = how
    }
}
