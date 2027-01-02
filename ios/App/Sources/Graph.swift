// The one thing that lives as long as the app: the server it is in and what it knows of it.
import AVFAudio
import AnarchyShared
import Foundation
import Network
import Observation
import UIKit
import WidgetKit

/// Between two askings of where a computer of the account is, while it is not reached.
private let soughtEvery: TimeInterval = 30
private let foundSite = "foundSite"

/// Where the accounts are. The walks of the tests put their own.
private var site: String {
    #if DEBUG
        if let site = UserDefaults.standard.string(forKey: "site") { return site }
    #endif
    return "https://\(serviceDomain)"
}

#if DEBUG
    /// The server a walk of the tests is already in, which it says as the app is opened.
    private var handed: Server? {
        let said = UserDefaults.standard
        guard let origin = said.string(forKey: "handedOrigin"), let cookie = said.string(forKey: "handedCookie") else {
            return nil
        }
        return Server(origin: origin, cookie: cookie)
    }
#endif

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

/// How long one may be away without being asked again, so that choosing a file or taking a picture is not leaving.
private let awayAllowed = Duration.seconds(30)

@MainActor @Observable
final class Graph {
    static let shared = Graph()

    let choices = Choices()
    private(set) var locked = Choices.lockChosen
    private var leftAt: ContinuousClock.Instant?
    let updating = Updating()
    let linking = Linking()
    let listening = Listening()
    private(set) var session: Session?
    private(set) var team = TeamState()
    /// Whether what was kept has been looked at.
    private(set) var ready = false
    /// What a notice or a widget asked to see, until a screen takes it: a place of the app as an address of
    /// the web, or nothing for the first screen.
    var asked: String??

    /// The call this device is on, or that rings for it.
    private(set) var call: LiveCall?
    /// Why the last call of a conversation was not made.
    var callProblem: (conversationId: String, text: String)?

    /// Whether the app is in front of the person.
    private(set) var visible = false

    @ObservationIgnored private(set) lazy var account = Account(
        site: site, before: UserDefaults.standard.string(forKey: foundSite), device: UIDevice.current.model,
        found: { UserDefaults.standard.set($0, forKey: foundSite) })
    @ObservationIgnored private(set) lazy var signingIn = SigningIn(
        account: account, vault: Keeper.Safe(), door: { _ in Door(device: deviceName) },
        enter: { [unowned self] server in await enter(server) })
    private var soughtAt = Date.distantPast

    private var store: SqliteStore?
    private var beginning: Task<Void, Never>?
    private var following: Task<Void, Never>?
    private var holds = 0
    /// The widgets are drawn once for the changes that come in a burst.
    private var redrawing: Task<Void, Never>?
    private var working: Task<Void, Never>?
    /// Why the server did not take something that was shared from another app.
    var unshared: String?
    private var sharing: Task<Void, Never>?
    private var seen: (() -> Void)?
    private let network = NWPathMonitor()
    /// Made at the first call: the system takes its time, which the opening of the app is spared.
    @ObservationIgnored private lazy var system = CallSystem()
    /// The ring already shown, not to ring again while the server still says it.
    private var rung: String?

    var words: any Words { AnarchyShared.words(for: choices.language) }
    var pages: any PageWords { pageWords(for: choices.language) }
    /// By which of the languages of the app what it packs is found.
    var tongue: String { AnarchyShared.tongue(of: choices.language) }

    private init() {
        network.pathUpdateHandler = { path in
            guard path.status == .satisfied else { return }
            Task { @MainActor in Graph.shared.tell { $0.retryNow() } }
        }
        network.start(queue: .global(qos: .utility))
    }

    func begin() async {
        if beginning == nil {
            beginning = Task {
                // What was attached the last time has gone or never will.
                try? FileManager.default.removeItem(at: Attached.folder)
                var kept = Keeper.server()
                #if DEBUG
                    if let handed {
                        if kept?.key != handed.key { await opened()?.erase() }
                        Keeper.keep(handed)
                        kept = handed
                    }
                #endif
                if let server = kept { await open(server) }
                ready = true
            }
        }
        await beginning?.value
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
            door: Door(device: deviceName), server: server, store: store,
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
        if case .offline = state.link { seek() }
        if before.link != .online && state.link == .online { sendShared() }
        if state.link == .signedOut {
            emptyWidgets()
        } else {
            tellWidgets(before, state)
            if before.workspace?.live != state.workspace?.live || before.link != state.link
                || before.workspace?.requests != state.workspace?.requests
                || before.workspace?.runs != state.workspace?.runs
            {
                tellWork()
            }
        }
        call?.follow(state.phone)
        if call == nil, let ringing = state.phone.ringing, ringing.id != rung {
            rung = ringing.id
            make(ringing.conversationId, ringing.agentId, .ring(ringing.id))
        }
    }

    /// What of the team a widget shows; the words of an answer being written are not of it.
    private func tellWidgets(_ before: TeamState, _ state: TeamState) {
        guard let server = session?.server.key, let workspace = state.workspace else { return }
        let old = before.workspace
        if old?.agents == workspace.agents && old?.requests == workspace.requests && old?.live == workspace.live
            && old?.runs == workspace.runs && old?.conversations == workspace.conversations
            && old?.itemsRev == workspace.itemsRev
        {
            return
        }
        shelf?.keep(Snapshot(server: server, workspace: workspace, language: choices.language))
        redrawing?.cancel()
        redrawing = Task {
            guard (try? await Task.sleep(for: .milliseconds(500))) != nil else { return }
            WidgetCenter.shared.reloadAllTimelines()
        }
    }

    /// The work that goes on, as the system shows it. One telling at a time, in the order of the news.
    private func tellWork() {
        guard let server = session?.server.key, team.workspace != nil else { return }
        let wanted = choices.notices ? goings(team, words, followed: followedWork()) : []
        let telling = Telling(
            goings: wanted, server: server, person: team.me, language: choices.language,
            online: team.link == .online, visible: visible)
        let last = working
        working = Task {
            await last?.value
            await tellSystem(telling)
        }
    }

    /// Leaving the server, or no longer being let in, empties every widget.
    private func emptyWidgets() {
        redrawing?.cancel()
        shelf?.forget()
        WidgetCenter.shared.reloadAllTimelines()
        let last = working
        working = Task {
            await last?.value
            await endWork()
        }
    }

    /// What was shared from another app and did not get to the server then goes now.
    private func sendShared() {
        guard sharing == nil, team.link == .online, let session, let shelf else { return }
        let server = session.server.key
        let waiting = shelf.parcels.filter { $0.server == server }
        guard !waiting.isEmpty else { return }
        let words = words
        let pages = pages
        sharing = Task {
            for parcel in waiting {
                let delivery = await session.deliver(parcel, from: shelf, words, pages)
                if delivery != .waits { shelf.drop(parcel) }
                if case .refused(let reason) = delivery {
                    unshared = words.unsent_said(words.refusal[reason] ?? reason)
                }
            }
            sharing = nil
        }
    }

    /// A place a button of a widget or a shortcut asked for, which comes before or after the app is in front.
    func takeAskedPlace() {
        guard let place = UserDefaults.standard.string(forKey: placeAsked) else { return }
        UserDefaults.standard.removeObject(forKey: placeAsked)
        asked = .some(place)
    }

    /// A place a widget asked to open, as an address of the web.
    func go(_ url: URL) {
        guard url.scheme == "anarchy",
            let place = URLComponents(url: url, resolvingAgainstBaseURL: false)?.queryItems?.first?.value,
            // A call is asked only by a button of a widget of the app, never by an address.
            !place.hasSuffix("/ligar")
        else { return }
        asked = .some(place)
    }

    /// A computer of the account that is not reached may answer elsewhere now, at another port.
    private func seek() {
        guard let made = session, let computer = made.server.computer,
            Date().timeIntervalSince(soughtAt) >= soughtEvery, let token = Keeper.Safe().signed()?.token
        else { return }
        soughtAt = Date()
        Task {
            guard case .success(let listed) = await account.computers(token),
                let found = listed.first(where: { $0.id == computer }), session === made,
                found.address != made.server.origin
            else { return }
            var server = made.server
            server.origin = found.address
            server.label = found.label
            await enter(server)
        }
    }

    /// Calls the bot of a conversation, or brings here the call of another device. The microphone is asked
    /// for at this moment.
    func ring(_ conversationId: String, _ agentId: String, from: CallFrom) async {
        if let call {
            if call.ringing { await answer() } else { call.minimized = false }
            return
        }
        callProblem = nil
        listening.stop()
        guard await AVAudioApplication.requestRecordPermission() else {
            callProblem = (conversationId, words.app_noMicrophone)
            return
        }
        guard team.link == .online else {
            callProblem = (conversationId, words.call_failed)
            return
        }
        make(conversationId, agentId, from)
    }

    /// Takes the call that rings, from a screen of the app.
    func answer() async {
        guard let call, call.ringing else { return }
        guard await AVAudioApplication.requestRecordPermission() else {
            callProblem = (call.conversationId, words.app_noMicrophone)
            call.hangUp()
            return
        }
        call.answer()
    }

    private func make(_ conversationId: String, _ agentId: String, _ from: CallFrom) {
        guard call == nil, let session else { return }
        // The link stays open while the call goes on, even with the app out of sight.
        let letGo = hold()
        let made = LiveCall(
            session, conversationId: conversationId, agentId: agentId, from: from, language: choices.language,
            system: system
        ) { [weak self] failed in
            letGo()
            guard let self else { return }
            call = nil
            if failed { callProblem = (conversationId, words.call_failed) }
        }
        call = made
        // The meeting of a group goes by the name of its conversation.
        let group = team.conversations[conversationId].flatMap { $0.agentIds.count > 1 ? $0.title : nil }
        made.begin(name: group.flatMap { $0.isEmpty ? nil : $0 } ?? team.agent(agentId).name)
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

    func unlock() {
        leftAt = nil
        locked = false
    }

    func appeared() {
        if choices.lock, let leftAt, ContinuousClock.now - leftAt >= awayAllowed { locked = true }
        visible = true
        takeAskedPlace()
        sendShared()
        seen = seen ?? hold()
        tell { $0.retryNow() }
        tellWork()
    }

    /// Closed in the background: at once, or after what the system gives when notices are wanted.
    func left() {
        leftAt = .now
        visible = false
        // What is shown may go without news from now on.
        tellWork()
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
        if let before {
            await before.stop()
            if before.server.key != server.key {
                await store?.erase()
                BackgroundPhotos.forget()
            }
        }
        team = TeamState()
        await open(server)
    }

    func leave() {
        guard let before = session, let store else { return }
        call?.hangUp()
        session = nil
        following?.cancel()
        team = TeamState()
        // The device leaves the account too: it is one of those the person sees there.
        let token = Keeper.Safe().signed()?.token
        signingIn.forget()
        Keeper.forget()
        Notices.forget()
        BackgroundPhotos.forget()
        emptyWidgets()
        Task { @TeamActor [account] in
            before.stop()
            store.erase()
            if let token { await account.signOut(token) }
        }
    }
}
