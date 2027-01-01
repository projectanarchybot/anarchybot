// The app in one server: the link, what it knows of the team and what it keeps. The screens read the states
// and call these.
import Foundation

/// Writing what streams at every word would cost more than the words.
private let keepAfter = Duration.seconds(1)
private let sent = 201
private let keptAlready = 200
private let titleLength = 60
private let photoKept = 204
/// The name the background is kept under on the device.
private let keptBackgroundName = "background"
private let keptOrderName = "order"

public func newId() -> String {
    UUID().uuidString.replacingOccurrences(of: "-", with: "").lowercased()
}

/// Milliseconds, as the server counts.
public func now() -> Int64 {
    Int64(Date().timeIntervalSince1970 * 1000)
}

@TeamActor
public final class Session: Listener, Sendable {
    let door: Door
    public nonisolated let server: Server
    private let store: any Store
    private let link: Link

    private var watchers: [Int: AsyncStream<TeamState>.Continuation] = [:]
    private var watcher = 0
    private var keeping: Task<Void, Never>?
    private var kept = TeamState()
    /// The pages being read, each with how to ask it again when it was asked for meanwhile.
    private var asking: Set<String> = []
    private var again: [String: @TeamActor () -> Void] = [:]
    /// The call this app is on, which is told what concerns it.
    weak var call: CallLine?

    public private(set) var state = TeamState() {
        didSet {
            if state != oldValue {
                for one in watchers.values { one.yield(state) }
            }
        }
    }

    private var looked: @Sendable (String, String) -> Void = { _, _ in }

    public init(door: Door, server: Server, store: any Store, zone: String, numbers: Numbers = Numbers()) {
        self.door = door
        self.server = server
        self.store = store
        link = Link(door: door, server: server, outbox: store, zone: zone, numbers: numbers)
        let loaded = store.load()
        kept.workspace = loaded.workspace
        kept.home = loaded.home
        kept.conversations = Dictionary(loaded.conversations.map { ($0.id, $0) }) { _, last in last }
        let waiting = store.waiting()
        kept.queued = Set(waiting.compactMap(\.messageId))
        kept.writes = waiting.filter { $0.messageId == nil }.map { Write(command: $0) }
        kept.background = Session.decoded(store.kept(keptBackgroundName))
        kept.order = Session.decoded(store.kept(keptOrderName)) ?? Arrangement()
        kept.way = kept.order.way ?? OwnWay()
        state = kept
        link.listener = self
    }

    private static func decoded<Kind: Decodable>(_ text: String?) -> Kind? {
        text.flatMap { try? JSONDecoder().decode(Kind.self, from: Data($0.utf8)) }
    }

    private func keep<Kind: Encodable>(_ value: Kind, as name: String) {
        guard let data = try? JSONEncoder().encode(value) else { return }
        store.keep(name, String(decoding: data, as: UTF8.self))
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

    /// Asks what a page shows. What was kept of it shows meanwhile, and stays without network.
    public func read<Answer>(_ question: Question<Answer>) {
        let name = question.name
        if state.read[name] == nil, let text = store.kept(name), let before = question.kept(text) {
            state.read[name] = before
        }
        if asking.contains(name) {
            again[name] = { [weak self] in self?.read(question) }
            return
        }
        asking.insert(name)
        // What was taken before it was asked is in the answer.
        let settled = state.writes.filter { $0.taken && question.shows.contains($0.command.type) }
        page(question, nil, 0, settled)
    }

    private func page<Answer>(_ question: Question<Answer>, _ before: Answer?, _ index: Int, _ settled: [Write]) {
        link.tell(question.command(index)) { [weak self] reply in
            guard let self else { return }
            if let one = reply.read(Answer.self, at: question.field) {
                var whole = one
                if let more = question.more {
                    let (joined, going) = more(before, one)
                    if going {
                        page(question, joined, index + 1, settled)
                        return
                    }
                    whole = joined
                }
                take(question, whole, settled)
            }
            asking.remove(question.name)
            again.removeValue(forKey: question.name)?()
        }
    }

    private func take<Answer>(_ question: Question<Answer>, _ answer: Answer, _ settled: [Write]) {
        guard let answered = question.answered(answer) else { return }
        var next = state
        next.writes.removeAll { settled.contains($0) }
        if next.read[question.name] != answered {
            next.read[question.name] = answered
            store.keep(question.name, answered.text)
        }
        state = next
    }

    /// Something the person writes that is not a message: it shows at once and waits for the network. One
    /// does not wait for the other to be answered, so that none is lost.
    public func write(_ command: Command) {
        var kept = command
        kept.written = newId()
        var next = state
        next.writes.append(Write(command: kept))
        next.denied = nil
        state = next
        link.tell(kept)
    }

    /// The person's own message as it is shown before the server says it.
    private func written(_ id: String, _ text: String, quotes: [Quote] = []) -> Message {
        Message(id: id, at: now(), text: text, by: state.author, quotes: quotes)
    }

    /// `steer` is who is answering now and is to be told at once; without it the message waits its turn.
    /// `id` is given for what was said, whose recording the server already keeps under it.
    public func send(
        _ conversationId: String, _ text: String, steer: String? = nil, id: String = newId(), quotes: [Quote] = []
    ) {
        var next = state
        next.queued.insert(id)
        next.refused[conversationId] = nil
        if steer == nil, let only = next.certainAnswerer(conversationId, text) {
            next.expected[conversationId] = Expected(agentId: only, after: id)
        }
        next.conversations[conversationId]?.say(written(id, text, quotes: quotes))
        state = next
        keepSoon()
        if let steer {
            link.tell(Commands.steer(conversationId, agentId: steer, messageId: id, text: text, quotes: quotes))
        } else {
            link.tell(Commands.send(conversationId, messageId: id, text: text, quotes: quotes))
        }
    }

    /// A new conversation with these bots and its first message, kept in a folder and with files if asked.
    public func create(
        _ agentIds: [String], _ text: String, conversationId: String = newId(), id: String = newId(),
        folderId: String? = nil, files: [(name: String, file: URL)] = []
    ) {
        // The message waits until the files are there.
        attach(conversationId, files)
        let title = text.split(separator: "\n", maxSplits: 1).first.map { String($0.prefix(titleLength)) } ?? ""
        var next = state
        next.queued.insert(id)
        next.conversations[conversationId] = Conversation(
            id: conversationId, title: title, agentIds: agentIds, messages: [written(id, text)])
        if let only = next.certainAnswerer(conversationId, text) {
            next.expected[conversationId] = Expected(agentId: only, after: id)
        }
        state = next
        link.tell(
            Commands.create(conversationId, agentIds: agentIds, messageId: id, text: text, folderId: folderId))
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

    /// Something whose answer the screen waits for, and nothing keeps. The result is why it was not taken.
    public func refusal(_ command: Command) async -> String? {
        let reply = await ask(command)
        return reply.error == nil ? nil : reply.reason
    }

    /// A new address to call a routine at, or why there is none.
    public func callAddress(_ routineId: String) async -> (CallAddress?, String?) {
        await told(.newCallAddress(routineId), "callAddress")
    }

    /// The form a sentence makes of a routine or an automation, `what` saying which, or why there is none.
    public func filled(_ what: String, from sentence: String) async -> (Value?, String?) {
        await told(.writeFrom(what, sentence), "filledForm")
    }

    /// The whole of a field of a thing that is only told by its end, when the server tells it.
    public func reveal(_ id: String, _ field: String) async -> String? {
        await ask(.revealItemField(id, field)).read(String.self, at: "revealed")
    }

    /// Reads what another assistant knew into sentences that wait for a yes. How many there were, and why not.
    public func bring(_ text: String) async -> (Int?, String?) {
        await told(.importMemory(text), "imported")
    }

    /// Keeps a document of the person, in `folder` when one is given. The status, or nothing when it never got
    /// there.
    public func keepDocument(_ name: String, file: URL, folder: String? = nil) async -> Int? {
        guard let (status, body) = await door.keepDocument(server, name: name, file: file) else { return nil }
        if let folder, let id = (try? JSONDecoder().decode(Value.self, from: body))?["id"]?.string {
            write(.moveFile(id, to: folder))
        }
        return status
    }

    /// Keeps a file of a skill that comes with a bot. Its id there, nothing when it was not taken.
    public func keepSkillFile(_ name: String, file: URL) async -> String? {
        guard let (status, body) = await door.keepSkillFile(server, name: name, file: file), (200...201) ~= status
        else { return nil }
        return (try? JSONDecoder().decode(Value.self, from: body))?["id"]?.string
    }

    /// A file of a conversation, which may not exist yet. The status, or nothing when it never got there.
    func upload(_ conversationId: String, name: String, file: URL) async -> Int? {
        await door.upload(server, conversationId: conversationId, name: name, file: file)
    }

    /// Writes down what was recorded; with a conversation it is kept there as the voice of `messageId`.
    /// Nothing when the server did not answer.
    public func hear(_ recording: URL, conversationId: String? = nil, messageId: String? = nil) async -> Heard? {
        await door.hear(server, file: recording, conversationId: conversationId, messageId: messageId)
    }

    #if !canImport(FoundationNetworking)
        /// A sound of the server, read as it arrives.
        public func sound(at path: String) async -> URLSession.AsyncBytes? {
            await door.stream(server, path: path)
        }
    #endif

    /// Why the choice of background was not taken, or nothing when it was.
    public func setBackground(_ choice: Background) async -> String? {
        await refusal(Commands.setBackground(choice))
    }

    public func removeBackgroundPhoto() async -> String? {
        await refusal(Commands.removeBackgroundPhoto())
    }

    /// Keeps the photo of the background, already made small and without where and when. Whether it got there.
    public func keepBackground(_ file: URL, color: String) async -> Bool {
        await door.keepBackground(server, color: color, file: file) == photoKept
    }

    /// Brings what is at `path` of the server into `file`.
    public func download(_ path: String, into file: URL) async -> Bool {
        await door.download(server, path: path, into: file)
    }

    /// What a plan would have done with what already happened. Spends nothing.
    public func past(_ automation: Value) async -> (AutomationPast?, String?) {
        await told(.automationPast(automation), "automationPast")
    }

    /// The runs of an automation that ended, with what each did.
    public func runsBack(_ id: String) async -> ([RunBack]?, String?) {
        await told(.automationRuns(id), "automationRuns")
    }

    /// Takes one run back, once, and is answered with what stayed.
    public func undo(_ id: String, run: Int64) async -> ([RunEntry]?, String?) {
        await told(.undoRun(id, run: run), "runLeft")
    }

    /// Says in a conversation made for it what an automation would do. Why not, when it would not.
    public func test(_ automation: Value, in conversationId: String) async -> String? {
        let reply = await ask(.testAutomation(automation, conversationId: conversationId))
        return reply.error == nil ? nil : reply.reason
    }

    /// Runs a flow with what is asked, in the conversation given. Why not, when it did not.
    public func run(flow id: String, in conversationId: String, asking text: String) async -> String? {
        let reply = await ask(.runFlow(id, conversationId: conversationId, messageId: newId(), text: text))
        return reply.error == nil ? nil : reply.reason
    }

    /// What the reply carries under `name`, or why there is none.
    public func told<Answer: Decodable & Sendable>(_ command: Command, _ name: String) async -> (Answer?, String?) {
        let reply = await ask(command)
        return (reply.read(Answer.self, at: name), reply.error == nil ? nil : reply.reason)
    }

    /// The answer to a command, or nothing when none came in time.
    func ask(_ command: Command, within patience: Duration) async -> Reply? {
        await withCheckedContinuation { waiting in
            let once = Once(waiting)
            let giving = Task {
                if (try? await Task.sleep(for: patience)) != nil { once.take(nil) }
            }
            tell(command) { reply in
                giving.cancel()
                once.take(reply)
            }
        }
    }

    /// Says a command whose answer is waited for by who asks, however long it takes.
    func tell(_ command: Command, reply: @escaping (Reply) -> Void) {
        link.tell(command, reply: reply)
    }

    /// Says a command of a call. Refused, it is not a thing the person wrote that was lost.
    func say(_ command: Command, reply: @escaping (Reply) -> Void = { _ in }) {
        link.tell(command, reply: reply)
    }

    /// Not now, to a call that rings: what it was about is told without it.
    public func decline(_ ringId: String) {
        say(.callDecline(ringId))
    }

    /// What the microphone takes. Without a connection it is dropped.
    func microphone(_ samples: Data) {
        link.sound(samples)
    }

    func sound(_ samples: Data) {
        call?.sound(samples)
    }

    /// What the camera sees. Without a connection it is dropped.
    func picture(_ jpeg: Data) {
        link.picture(jpeg)
    }

    /// Says a command and waits for what the server answers to it.
    func ask(_ command: Command) async -> Reply {
        await withCheckedContinuation { done in
            link.tell(command) { done.resume(returning: $0) }
        }
    }

    /// Nil when the report got there, or why not.
    public func report(_ conversationId: String, messageId: String, reason: String, note: String, answer: Bool)
        async -> String?
    {
        await refusal(
            Commands.report(conversationId, messageId: messageId, reason: reason, note: note, answer: answer))
    }

    public func eraseAccount() async -> String? {
        await refusal(Commands.eraseAccount())
    }

    /// Asks the server to update itself, which is open to an app it is too old for. The status, or nothing
    /// when it never got there.
    public func askUpdate() async -> Int? {
        await door.askUpdate(server)
    }

    /// What the server says of the version it keeps for the apps.
    public func offer() async -> ServerOffer? {
        await door.offer(server)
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
            var next = state
            next.home = home
            // The answer about the routines stays said until a home made after it arrives.
            next.writes.removeAll { $0.taken && $0.command.type == "keepRoutines" }
            state = next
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
        // How the calls stand is said again by the next connection.
        if now != .online { state.phone = Phone() }
        if now == .online { askHome() }
        call?.linked(now)
    }

    func frame(_ frame: Frame) {
        switch frame {
        case .teams(let workspace):
            state.workspace = workspace
            keepSoon()
        case .change(_, _, .serviceOffers(_, let person)) where person != state.me:
            break
        case .change(_, let conversationId, let event):
            take(event, of: conversationId)
        case .look(let setting, let value):
            looked(setting, value)
        case .call(let news):
            call?.news(news)
        case .phone(let phone):
            state.phone = phone
        case .arranged(let order):
            var next = state
            next.order = order
            next.way = order.way ?? OwnWay()
            state = next
            keep(order, as: keptOrderName)
        case .background(let background):
            state.background = background
            keep(background, as: keptBackgroundName)
        case .welcome(_, _, let server):
            state.serverVersion = server.version
        case .reply:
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
        if let id = command.messageId {
            state.queued.remove(id)
            return
        }
        for at in state.writes.indices where state.writes[at].command.key == command.key {
            state.writes[at].taken = true
        }
        // The order is told by itself and not read: what was taken is kept as part of it.
        if arrangingCommands.contains(command.type) {
            state.order = state.order.after([Write(command: command)])
            state.writes.removeAll { $0.command.key == command.key }
        }
        // Nothing says by itself that the line changed.
        if command.type == "lineUp" { read(Questions.line) }
        if command.type == "keepRoutines" { askHome() }
    }

    /// A write sent twice, when the answer to the first was lost, is refused for what it already did.
    private func deny(_ command: Command, reason: String) {
        let made = command.fields["item"]?["version"] == .number(0)
        let done = (made && reason == "changed") || (command.type == "removeItem" && reason == "missing")
        var next = state
        next.writes.removeAll { $0.command.key == command.key }
        next.denied = done ? nil : reason
        state = next
    }

    func refused(_ command: Command, reason: String) {
        guard let messageId = command.messageId else { return deny(command, reason: reason) }
        guard let id = command.conversationId else { return }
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

/// Resumes who waits one time only, by whichever comes first.
@TeamActor
private final class Once {
    private var waiting: CheckedContinuation<Reply?, Never>?

    init(_ waiting: CheckedContinuation<Reply?, Never>) {
        self.waiting = waiting
    }

    func take(_ reply: Reply?) {
        waiting?.resume(returning: reply)
        waiting = nil
    }
}
