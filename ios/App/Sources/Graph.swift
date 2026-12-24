// The one thing that lives as long as the app: the server it is in and what it knows of it.
import AnarchyShared
import Foundation
import Network
import Observation
import UIKit

/// The system gives some half a minute to an app that leaves the screen.
private let grace = Duration.seconds(25)

/// What is still held after the app left the screen.
@MainActor
private final class Grace {
    var task = UIBackgroundTaskIdentifier.invalid
    private var letGo: (() -> Void)?

    init(_ letGo: @escaping () -> Void) {
        self.letGo = letGo
    }

    func end() {
        letGo?()
        letGo = nil
        UIApplication.shared.endBackgroundTask(task)
        task = .invalid
    }
}

@MainActor @Observable
final class Graph {
    static let shared = Graph()

    /// The server lists this device by it (crates/server/src/access.rs).
    static var device: String { "anarchy-ios (\(UIDevice.current.model); iOS \(UIDevice.current.systemVersion))" }

    let choices = Choices()
    private(set) var session: Session?
    private(set) var team = TeamState()
    /// Whether what was kept has been looked at.
    private(set) var ready = false
    /// What a notice asked to see, until a screen takes it: a conversation, or nothing for the first screen.
    var asked: String??

    /// Whether the app is in front of the person.
    private(set) var visible = false

    private var store: SqliteStore?
    private var beginning: Task<Void, Never>?
    private var following: Task<Void, Never>?
    private var holds = 0
    private var seen: (() -> Void)?
    private let network = NWPathMonitor()

    var words: any Words { AnarchyShared.words(for: choices.language) }

    private init() {
        network.pathUpdateHandler = { [weak self] path in
            guard path.status == .satisfied else { return }
            Task { @MainActor in self?.tell { $0.retryNow() } }
        }
        network.start(queue: .global(qos: .utility))
    }

    func begin() async {
        let task =
            beginning
            ?? Task {
                // What was attached the last time has gone or never will.
                try? FileManager.default.removeItem(at: Attached.folder)
                if let server = Keeper.server() { await open(server) }
                ready = true
            }
        beginning = task
        await task.value
    }

    private func opened() async -> SqliteStore? {
        if let store { return store }
        var folder = URL.applicationSupportDirectory.appending(path: "seen", directoryHint: .isDirectory)
        try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        var values = URLResourceValues()
        values.isExcludedFromBackup = true
        try? folder.setResourceValues(values)
        store = try? await SqliteStore(file: folder.appending(path: "seen.db"))
        return store
    }

    private func open(_ server: Server) async {
        guard let store = await opened() else { return }
        let made = await Session(
            door: Door(device: Self.device, print: server.print), server: server, store: store,
            zone: TimeZone.current.identifier)
        await made.whenLooked { setting, value in
            Task { @MainActor in Graph.shared.choices.take(setting, value) }
        }
        session = made
        following?.cancel()
        let states = await made.states()
        following = Task {
            for await state in states { take(state) }
        }
        if holds > 0 { await made.start() }
    }

    private func take(_ state: TeamState) {
        let before = team
        team = state
        if !visible && choices.notices { Notices.tell(before, state, words) }
    }

    /// Does something with the session, in its own actor, in the order asked.
    func tell(_ action: @escaping @TeamActor @Sendable (Session) -> Void) {
        guard let session else { return }
        Task { @TeamActor in action(session) }
    }

    /// The link is open while somebody needs it: a screen that is seen, or a notice being answered or looked
    /// for. What is given back lets go.
    func hold() -> () -> Void {
        holds += 1
        if holds == 1 { tell { $0.start() } }
        var held = true
        return {
            guard held else { return }
            held = false
            self.holds -= 1
            if self.holds == 0 { self.tell { $0.stop() } }
        }
    }

    func appeared() {
        visible = true
        seen = seen ?? hold()
        tell { $0.retryNow() }
    }

    /// Closed in the background: at once, or after what the system gives when notices are wanted.
    func left() {
        visible = false
        guard let letGo = seen else { return }
        seen = nil
        guard choices.notices, session != nil else { return letGo() }
        Notices.lookLater()
        let last = Grace(letGo)
        let timer = Task {
            guard (try? await Task.sleep(for: grace)) != nil else { return }
            last.end()
        }
        last.task = UIApplication.shared.beginBackgroundTask {
            MainActor.assumeIsolated {
                timer.cancel()
                last.end()
            }
        }
    }

    /// The system woke the app to look for what is new.
    func look() async {
        await begin()
        guard choices.notices, session != nil else { return }
        Notices.lookLater()
        let letGo = hold()
        for _ in 0..<40 where team.link != .online {
            try? await Task.sleep(for: .milliseconds(250))
        }
        // A moment for what comes right after.
        try? await Task.sleep(for: .seconds(2))
        letGo()
    }

    func enter(_ server: Server) async {
        let before = session
        Keeper.keep(server)
        if let before { await before.stop() }
        team = TeamState()
        await open(server)
    }

    func leave() {
        guard let before = session, let store else { return }
        session = nil
        following?.cancel()
        team = TeamState()
        Keeper.forget()
        Notices.forget()
        Task { @TeamActor in
            before.stop()
            store.erase()
        }
    }
}
