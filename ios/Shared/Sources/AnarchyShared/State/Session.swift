// The app in one server: the link, what it knows of the team and what it keeps. The screens read the states
// and call these.
import Foundation

/// Writing what streams at every word would cost more than the words.
private let keepAfter = Duration.seconds(1)
private let sent = 201
private let keptAlready = 200
private let titleLength = 60

public func newId() -> String {
    UUID().uuidString.replacingOccurrences(of: "-", with: "").lowercased()
}

/// Milliseconds, as the server counts.
public func now() -> Int64 {
    Int64(Date().timeIntervalSince1970 * 1000)
}

@TeamActor
public final class Session: Listener {
    private let door: Door
    public nonisolated let server: Server
    private let store: any Store
    private let link: Link

    private var watchers: [Int: AsyncStream<TeamState>.Continuation] = [:]
    private var watcher = 0
    private var keeping: Task<Void, Never>?
    private var kept = TeamState()

    public private(set) var state = TeamState() {
        didSet {
            if state != oldValue {
                for one in watchers.values { one.yield(state) }
            }
        }
    }

    private var looked: @Sendable (String, String) -> Void = { _, _ in }

    public init(door: Door, server: Server, store: any Store, zone: String) {
        self.door = door
        self.server = server
        self.store = store
        link = Link(door: door, server: server, outbox: store, zone: zone)
        let loaded = store.load()
        kept.workspace = loaded.workspace
        kept.home = loaded.home
        kept.conversations = Dictionary(loaded.conversations.map { ($0.id, $0) }) { _, last in last }
        kept.queued = Set(store.waiting().compactMap(\.messageId))
        state = kept
        link.listener = self
    }

    /// The state now and each one after it; a slow reader only sees the last.
    public func states() -> AsyncStream<TeamState> {
        let (stream, continuation) = AsyncStream.makeStream(of: TeamState.self, bufferingPolicy: .bufferingNewest(1))
        watcher += 1
        let id = watcher
        watchers[id] = continuation
        continuation.yield(state)
        continuation.onTermination = { [weak self] _ in
            guard let self else { return }
            Task { @TeamActor in self.watchers[id] = nil }
        }
        return stream
    }

    /// A look the server asks this device to take, `theme` or `language` and its value.
    public func whenLooked(_ take: @escaping @Sendable (String, String) -> Void) {
        looked = take
    }

    public func start() {
        link.start()
    }

    public func stop() {
        link.stop()
        keepNow()
    }

    public func retryNow() {
        link.retryNow()
    }

    public func open(_ conversationId: String) {
        link.tell(Commands.open(conversationId))
    }

    public func watching(_ conversationId: String?) {
        link.watching(conversationId)
    }

    /// The person's own message as it is shown before the server says it.
    private func written(_ id: String, _ text: String) -> Message {
        Message(id: id, at: now(), text: text, by: state.author)
    }

    /// `steer` is who is answering now and is to be told at once; without it the message waits its turn.
    public func send(_ conversationId: String, _ text: String, steer: String? = nil) {
        let id = newId()
        var next = state
        next.queued.insert(id)
        next.refused[conversationId] = nil
        if steer == nil, let only = next.certainAnswerer(conversationId, text) {
            next.expected[conversationId] = Expected(agentId: only, after: id)
        }
        next.conversations[conversationId]?.say(written(id, text))
        state = next
        keepSoon()
        if let steer {
            link.tell(Commands.steer(conversationId, agentId: steer, messageId: id, text: text))
        } else {
            link.tell(Commands.send(conversationId, messageId: id, text: text))
        }
    }

    /// A new conversation with these bots, and its first message.
    public func create(_ agentIds: [String], _ text: String, conversationId: String = newId()) {
        let id = newId()
        let title = text.split(separator: "\n", maxSplits: 1).first.map { String($0.prefix(titleLength)) } ?? ""
        var next = state
        next.queued.insert(id)
        next.conversations[conversationId] = Conversation(
            id: conversationId, title: title, agentIds: agentIds, messages: [written(id, text)])
        if let only = next.certainAnswerer(conversationId, text) {
            next.expected[conversationId] = Expected(agentId: only, after: id)
        }
        state = next
        link.tell(Commands.create(conversationId, agentIds: agentIds, messageId: id, text: text))
    }

    public func stopAnswer(_ conversationId: String, agentId: String) {
        link.tell(Commands.stop(conversationId, agentId: agentId))
    }

    public func resume(_ conversationId: String, agentId: String) {
        link.tell(Commands.resume(conversationId, agentId: agentId))
    }

    /// Says yes or no, with what the person adds to the step of a flow. The result is why it was not taken, or
    /// nothing when it was.
    public func answer(_ approvalId: String, _ answer: String, adding text: String = "") async -> String? {
        await refusal(Commands.answer(approvalId, answer, text: text))
    }

    public func addBot(name: String, does: String, shape: String, color: String) async -> String? {
        await refusal(Commands.addBot(newId(), name: name, does: does, shape: shape, color: color))
    }

    private func refusal(_ command: Command) async -> String? {
        let reply = await ask(command)
        return reply.error == nil ? nil : reply.reason
    }

    /// Says a command and waits for what the server answers to it.
    func ask(_ command: Command) async -> Reply {
        await withCheckedContinuation { done in
            link.tell(command) { done.resume(returning: $0) }
        }
    }

    public func loadOlder(_ conversationId: String) {
        guard let first = state.conversations[conversationId]?.messages.first else { return }
        link.tell(Commands.older(conversationId, before: first.id)) { [weak self] reply in
            guard let self, let older = reply.read(Older.self, at: "older") else { return }
            state.conversations[conversationId]?.messages.insert(contentsOf: older.messages, at: 0)
            state.conversations[conversationId]?.hasOlder = older.hasOlder
            keepSoon()
        }
    }

    public func askHome() {
        link.tell(Commands.home()) { [weak self] reply in
            guard let self, let home = reply.read(Home.self, at: "home") else { return }
            state.home = home
            keepSoon()
        }
    }

    /// Messages of the conversation wait until the files are there.
    public func attach(_ conversationId: String, _ files: [(name: String, file: URL)]) {
        for (name, file) in files {
            link.hold(conversationId)
            var one = Sending(conversationId: conversationId, name: name)
            state.sending.append(one)
            let door = door
            let server = server
            Task {
                let status = await door.upload(server, conversationId: conversationId, name: name, file: file)
                if let at = state.sending.firstIndex(of: one) { state.sending.remove(at: at) }
                if status != sent && status != keptAlready {
                    one.failed = status.map(String.init) ?? "offline"
                    state.sending.append(one)
                }
                link.release(conversationId)
            }
        }
    }

    public func forget(_ sending: Sending) {
        state.sending.removeAll { $0 == sending }
    }

    func linked(_ now: LinkState) {
        state.link = now
        if now == .online { askHome() }
    }

    func frame(_ frame: Frame) {
        switch frame {
        case .teams(let workspace):
            state.workspace = workspace
            keepSoon()
        case .change(_, let conversationId, let event):
            take(event, of: conversationId)
        case .look(let setting, let value):
            looked(setting, value)
        case .welcome, .reply:
            break
        }
    }

    private func take(_ event: Event, of conversationId: String) {
        var next = state
        if case .whole(let conversation) = event {
            next.conversations[conversationId] = conversation
        } else if let before = next.conversations[conversationId] {
            next.conversations[conversationId] = before.after(event)
        }
        if let expected = next.expected[conversationId], ends(expected, event) {
            next.expected[conversationId] = nil
        }
        state = next
        keepSoon()
    }

    /// Whether the event says what the expected answer only guessed.
    private func ends(_ expected: Expected, _ event: Event) -> Bool {
        switch event {
        case .whole(let conversation): conversation.messages.last?.id != expected.after
        case .said(let message): message.agentId != nil
        case .activities(let activities):
            activities.contains { $0.agentId == expected.agentId && $0.state != "working" }
        case .removed: true
        default: false
        }
    }

    func taken(_ command: Command) {
        if let id = command.messageId { state.queued.remove(id) }
    }

    func refused(_ command: Command, reason: String) {
        guard let id = command.conversationId, let messageId = command.messageId else { return }
        var next = state
        if command.type == "create" {
            next.conversations[id] = nil
        } else {
            next.conversations[id]?.messages.removeAll { $0.id == messageId }
        }
        next.queued.remove(messageId)
        next.refused[id] = Refusal(reason: reason, text: command.messageText ?? "")
        if next.expected[id]?.after == messageId { next.expected[id] = nil }
        state = next
        keepSoon()
    }

    private func keepSoon() {
        guard keeping == nil else { return }
        keeping = Task {
            guard (try? await Task.sleep(for: keepAfter)) != nil else { return }
            keepNow()
        }
    }

    /// A conversation the workspace does not list keeps nothing, and is never written to the device.
    private func keepNow() {
        keeping?.cancel()
        keeping = nil
        guard let workspace = state.workspace else { return }
        let listed = Set(workspace.conversations.map(\.id))
        if workspace != kept.workspace {
            store.keep(workspace)
            store.keepOnly(listed)
        }
        if let home = state.home, home != kept.home { store.keep(home) }
        for one in state.conversations.values where listed.contains(one.id) && one != kept.conversations[one.id] {
            store.keep(one)
        }
        kept = state
    }
}
