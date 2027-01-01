// A door between the app and the server that can be shut, to try falling and coming back.
import Foundation
import Network
import os

private struct PortTaken: Error, CustomStringConvertible {
    let port: NWEndpoint.Port
    var description: String { "the wall could not listen on \(port): is another still up there?" }
}

/// What the wall says by itself to a request, its head and its body, or nothing for what goes on to the server.
typealias Answer = @Sendable (_ head: String, _ body: String) -> String?

/// Listens at `port` and passes everything on to `target`, both of this machine, but what it is told to answer
/// by itself. It has a queue of its own, where
/// all it keeps is touched: the one of the main thread stands still while a test waits.
final class Wall: @unchecked Sendable {
    private let turn = DispatchQueue(label: "wall")
    private let port: NWEndpoint.Port
    private let target: NWEndpoint.Port
    private let answer: Answer?
    private var listener: NWListener?
    private var open: [NWConnection] = []

    init(port: UInt16, to target: UInt16, answering answer: Answer? = nil) {
        self.answer = answer
        self.port = NWEndpoint.Port(integerLiteral: port)
        self.target = NWEndpoint.Port(integerLiteral: target)
    }

    /// Comes back once it listens. A wall that could not would leave the door of another one standing, which
    /// shutting this one does not close.
    func up() throws {
        let answered = DispatchSemaphore(value: 0)
        let listens = OSAllocatedUnfairLock(initialState: false)
        try turn.sync {
            guard listener == nil else {
                listens.withLock { $0 = true }
                answered.signal()
                return
            }
            let parameters = NWParameters.tcp
            parameters.allowLocalEndpointReuse = true
            let made = try NWListener(using: parameters, on: port)
            made.newConnectionHandler = { self.join($0) }
            made.stateUpdateHandler = { state in
                switch state {
                case .ready:
                    listens.withLock { $0 = true }
                    answered.signal()
                case .failed: answered.signal()
                default: break
                }
            }
            made.start(queue: turn)
            listener = made
        }
        guard answered.wait(timeout: .now() + patience) == .success, listens.withLock({ $0 }) else {
            shut()
            throw PortTaken(port: port)
        }
    }

    func shut() {
        turn.sync {
            listener?.cancel()
            listener = nil
            for one in open { one.cancel() }
            open = []
        }
    }

    private func join(_ from: NWConnection) {
        open.append(from)
        from.start(queue: turn)
        if answer == nil { through(from, Data()) } else { gather(from, Data()) }
    }

    /// Waits for the whole of the first request, which says whether it is one the wall answers. Who is
    /// answered is told the connection closes, so that no other request comes by it.
    private func gather(_ from: NWConnection, _ held: Data) {
        from.receive(minimumIncompleteLength: 1, maximumLength: 64 * 1024) { data, _, ended, error in
            let all = held + (data ?? Data())
            if let request = whole(all) {
                if let said = self.answer?(request.head, request.body) {
                    from.send(content: Data(said.utf8), completion: .contentProcessed { _ in from.cancel() })
                } else {
                    self.through(from, all)
                }
            } else if ended || error != nil {
                from.cancel()
            } else {
                self.gather(from, all)
            }
        }
    }

    private func through(_ from: NWConnection, _ first: Data) {
        let on = NWConnection(host: "127.0.0.1", port: target, using: .tcp)
        open.append(on)
        on.start(queue: turn)
        if !first.isEmpty { on.send(content: first, completion: .contentProcessed { _ in }) }
        pass(from, to: on)
        pass(on, to: from)
    }

    private func pass(_ from: NWConnection, to: NWConnection) {
        from.receive(minimumIncompleteLength: 1, maximumLength: 64 * 1024) { data, _, ended, error in
            if let data, !data.isEmpty {
                to.send(content: data, completion: .contentProcessed { _ in })
            }
            if ended || error != nil {
                from.cancel()
                to.cancel()
            } else {
                self.pass(from, to: to)
            }
        }
    }
}

/// A request whose head and as much body as it says have come.
private func whole(_ data: Data) -> (head: String, body: String)? {
    guard let end = data.range(of: Data("\r\n\r\n".utf8)) else { return nil }
    let head = String(decoding: data[data.startIndex..<end.lowerBound], as: UTF8.self)
    let length =
        head.split(separator: "\r\n").first { $0.lowercased().hasPrefix("content-length:") }
        .flatMap { Int($0.drop { $0 != ":" }.dropFirst().trimmingCharacters(in: .whitespaces)) } ?? 0
    let body = data[end.upperBound...]
    return body.count >= length ? (head, String(decoding: body, as: UTF8.self)) : nil
}
