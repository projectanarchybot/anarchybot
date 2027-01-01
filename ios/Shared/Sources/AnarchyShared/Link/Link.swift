// The server through one WebSocket that is opened again whenever it falls. The protocol of coming back is
// that of the web (web/src/lib/server.ts): each connection says what is on screen and the last event seen
// of it, and sends again the commands that had no answer.
import Foundation

#if canImport(FoundationNetworking)
    import FoundationNetworking
#endif

private let firstWait = 0.3
private let longestWait = 10.0
private let spread = 0.3
private let steady: TimeInterval = 5
private let pingEvery = Duration.seconds(30)
private let mostDoublings = 10
/// How the server closes on an app of a contract it no longer takes (crates/server/src/contract.rs).
private let appTooOldCode = 4426
/// A conversation that opens may be far larger than what the system takes by itself.
private let largestFrame = 64 * 1024 * 1024

/// One thing at a time, away from the screen: the connection, the session and the cache run in it.
@globalActor public actor TeamActor {
    public static let shared = TeamActor()
}

public enum LinkState: Sendable, Equatable {
    case connecting
    case online
    case offline(retryAt: Date)
    case signedOut
    /// The server no longer takes this app: it has to be updated.
    case appTooOld
    /// The server is older than this app can speak with. It is tried again until it is updated.
    case serverTooOld(name: String?)
}

/// What the link is told of and says.
@TeamActor
protocol Listener: AnyObject {
    func linked(_ state: LinkState)
    func frame(_ frame: Frame)
    /// What the person wrote got there.
    func taken(_ command: Command)
    /// The server did not take it: the screen already showed it.
    func refused(_ command: Command, reason: String)
    /// What the bot says in a call.
    func sound(_ samples: Data)
}

/// Where what the person wrote waits until the server takes it, to outlive the app.
@TeamActor
public protocol Outbox: AnyObject {
    func waiting() -> [Command]
    func hold(_ command: Command)
    func release(_ command: Command)
}

@TeamActor
final class Link {
    private struct Waiting {
        var command: Command
        var reply: ((Reply) -> Void)?
    }

    private let door: Door
    private let server: Server
    private let outbox: any Outbox
    private let zone: String
    private let numbers: Numbers
    /// Why the two do not understand each other, until a greeting says that they do.
    private var apart: LinkState?
    weak var listener: (any Listener)?

    private var socket: URLSessionWebSocketTask?
    private var pinging: Task<Void, Never>?
    private var retry: Task<Void, Never>?
    private var welcomed: Date?
    private var failures = 0
    private var requests: Int64 = 0
    private var run: String?
    private var me: Me?
    private var watched: String?
    private var project: String?
    /// Conversations on this app, each with the last event seen.
    private var shown: [String: Int64?] = [:]
    private var waiting: [Int64: Waiting] = [:]
    /// Conversations with files on the way, and what waits so that the bots find them there.
    private var held: [String: (files: Int, commands: [Command])] = [:]
    private var wanted = false

    init(door: Door, server: Server, outbox: any Outbox, zone: String, numbers: Numbers) {
        self.numbers = numbers
        self.door = door
        self.server = server
        self.outbox = outbox
        self.zone = zone
        for command in outbox.waiting() {
            requests += 1
            waiting[requests] = Waiting(command: command)
        }
    }

    func start() {
        wanted = true
        if socket == nil { connect() }
    }

    /// Quiet while the app is not seen.
    func stop() {
        wanted = false
        retry?.cancel()
        retry = nil
        drop()
        welcomed = nil
    }

    /// The network is back, or the person is: no reason to keep waiting.
    func retryNow() {
        guard wanted, retry != nil else { return }
        retry?.cancel()
        retry = nil
        connect()
    }

    func tell(_ command: Command, reply: ((Reply) -> Void)? = nil) {
        let conversationId = command.conversationId
        if command.type == "open", let conversationId, shown[conversationId] == nil {
            shown.updateValue(nil, forKey: conversationId)
        }
        if command.key != nil { outbox.hold(command) }
        if command.isMessage {
            if command.type == "create", let conversationId { shown.updateValue(nil, forKey: conversationId) }
            if let conversationId, held[conversationId] != nil {
                held[conversationId]?.commands.append(command)
                return
            }
        }
        requests += 1
        waiting[requests] = Waiting(command: command, reply: reply)
        write(command.frame(requests))
    }

    /// Keeps messages of a conversation waiting until `release` is called.
    func hold(_ conversationId: String) {
        held[conversationId, default: (0, [])].files += 1
    }

    func release(_ conversationId: String) {
        guard let (files, commands) = held[conversationId] else { return }
        if files > 1 {
            held[conversationId]?.files -= 1
        } else {
            held[conversationId] = nil
            for command in commands { tell(command) }
        }
    }

    /// What the microphone takes in a call. It is of now: without a connection nothing keeps it.
    /// What the microphone of a call took: dropped while there is no connection.
    func sound(_ samples: Data) {
        binary(microphoneFrame, samples)
    }

    /// What the camera of a call sees: nothing ends the showing.
    func picture(_ jpeg: Data) {
        binary(pictureFrame, jpeg)
    }

    private func binary(_ kind: UInt8, _ rest: Data) {
        guard welcomed != nil else { return }
        var frame = Data([kind])
        frame.append(rest)
        socket?.send(.data(frame)) { _ in }
    }

    func watching(_ conversationId: String?) {
        watched = conversationId
        writeWatched()
    }

    private func writeWatched() {
        requests += 1
        var fields: [String: Value] = ["type": .text("watching"), "request": .number(requests)]
        fields["conversationId"] = watched.map(Value.text)
        write(json(fields))
    }

    /// Nothing goes before the server said that it understands this app. What matters is sent then, and again
    /// with each new connection.
    private func write(_ frame: String) {
        if welcomed != nil { send(frame) }
    }

    private func send(_ frame: String) {
        socket?.send(.string(frame)) { _ in }
    }

    private func say(_ state: LinkState) {
        listener?.linked(apart ?? state)
    }

    private func connect() {
        say(.connecting)
        guard let task = door.socket(server) else { return }
        task.maximumMessageSize = largestFrame
        socket = task
        task.resume()
        // The system holds what is written until the socket is open.
        opened()
        listen(task)
        pinging = Task { [weak self] in
            while (try? await Task.sleep(for: pingEvery)) != nil {
                self?.ping(task)
            }
        }
    }

    private func ping(_ task: URLSessionWebSocketTask) {
        task.sendPing { error in
            if error != nil { task.cancel() }
        }
    }

    private func drop() {
        pinging?.cancel()
        pinging = nil
        socket?.cancel(with: .normalClosure, reason: nil)
        socket = nil
    }

    private func listen(_ task: URLSessionWebSocketTask) {
        task.receive { [weak self] result in
            guard let self else { return }
            Task { @TeamActor in
                took(result, from: task)
            }
        }
    }

    /// What an abandoned socket says is not heard.
    private func took(_ result: Result<URLSessionWebSocketTask.Message, any Error>, from task: URLSessionWebSocketTask)
    {
        guard task === socket else { return }
        switch result {
        case .success(let message):
            switch message {
            case .string(let text):
                if let frame = decodeFrame(Data(text.utf8)) { receive(frame) }
            case .data(let data):
                if data.first == speechFrame { listener?.sound(Data(data.dropFirst())) }
            @unknown default:
                break
            }
            listen(task)
        case .failure:
            fell(code: task.closeCode.rawValue)
        }
    }

    private func opened() {
        let seen = shown.map { id, seq in
            var one: [String: Value] = ["id": .text(id)]
            one["seq"] = seq.map(Value.number)
            return Value.object(one)
        }
        var start: [String: Value] = [
            "type": .text("start"), "zone": .text(zone), "open": .list(seen),
            "contract": .number(Int64(numbers.speaks)), "least": .number(Int64(numbers.least)),
        ]
        start["run"] = run.map(Value.text)
        start["projectId"] = project.map(Value.text)
        send(json(start))
    }

    /// What was written while the server had not yet spoken goes to it now.
    private func greeted() {
        welcomed = Date()
        if watched != nil { writeWatched() }
        for (request, one) in waiting.sorted(by: { $0.key < $1.key }) {
            write(one.command.frame(request))
        }
        // Last: what is asked on being told goes by itself, and would be sent twice.
        listener?.linked(.online)
    }

    private func receive(_ frame: Frame) {
        switch frame {
        case .welcome(let run, let me, let server):
            guard understood(server) else { return }
            // Another run of the server counts from the start again.
            if run != self.run {
                for id in shown.keys { shown.updateValue(nil, forKey: id) }
            }
            self.run = run
            self.me = me
            greeted()
        case .reply(let reply):
            settle(reply)
            return
        case .teams(var workspace):
            project = workspace.project?.id
            workspace.me = me
            listener?.frame(.teams(workspace))
            return
        case .change(let seq, let conversationId, let event):
            if event == .removed {
                shown[conversationId] = nil
            } else if let seq {
                shown.updateValue(seq, forKey: conversationId)
            }
        case .look, .call, .phone, .arranged, .background:
            break
        }
        listener?.frame(frame)
    }

    /// Whether the two understand each other. When they do not, the connection is let go of and what waits is
    /// kept: an app too old waits to be updated, a server too old is tried again.
    private func understood(_ server: Greeting) -> Bool {
        apart = numbers.apart(from: server)
        guard let why = apart else { return true }
        drop()
        if why == .appTooOld {
            wanted = false
            listener?.linked(why)
        } else {
            later()
        }
        return false
    }

    private func settle(_ reply: Reply) {
        guard let one = waiting.removeValue(forKey: reply.request) else { return }
        if one.command.key != nil {
            outbox.release(one.command)
            if reply.error == nil { listener?.taken(one.command) }
        }
        if reply.error != nil && one.reply == nil {
            if let id = one.command.conversationId, one.command.type == "create" {
                shown[id] = nil
            }
            listener?.refused(one.command, reason: reply.reason)
        }
        one.reply?(reply)
    }

    /// A refused connection does not say why, so the server is asked whether the app may come in at all.
    private func fell(code: Int) {
        drop()
        let wasSteady = welcomed.map { Date().timeIntervalSince($0) >= steady } == true
        let wasIn = welcomed != nil
        welcomed = nil
        guard wanted else { return }
        if code == appTooOldCode {
            apart = .appTooOld
            wanted = false
            listener?.linked(.appTooOld)
            return
        }
        let ended = code == URLSessionWebSocketTask.CloseCode.policyViolation.rawValue
        if wasSteady { failures = 0 }
        let door = door
        let server = server
        Task {
            var out = false
            if !wasIn || ended {
                out = await door.lockedOut(server)
            }
            if out {
                wanted = false
                listener?.linked(.signedOut)
            } else {
                later()
            }
        }
    }

    private func later() {
        guard wanted, socket == nil, retry == nil else { return }
        let usual = min(longestWait, firstWait * Double(1 << min(failures, mostDoublings)))
        let wait = usual * (1 - spread * Double.random(in: 0..<1))
        failures += 1
        say(.offline(retryAt: Date().addingTimeInterval(wait)))
        retry = Task {
            guard (try? await Task.sleep(for: .seconds(wait))) != nil else { return }
            retry = nil
            connect()
        }
    }
}
