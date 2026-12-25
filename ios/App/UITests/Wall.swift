// A door between the app and the server that can be shut, to try falling and coming back.
import Foundation
import Network

/// Listens at `port` and passes everything on to `target`, both of this machine. It has a queue of its own, where
/// all it keeps is touched: the one of the main thread stands still while a test waits.
final class Wall: @unchecked Sendable {
    private let turn = DispatchQueue(label: "wall")
    private let port: NWEndpoint.Port
    private let target: NWEndpoint.Port
    private var listener: NWListener?
    private var open: [NWConnection] = []

    init(port: UInt16, to target: UInt16) {
        self.port = NWEndpoint.Port(integerLiteral: port)
        self.target = NWEndpoint.Port(integerLiteral: target)
    }

    func up() throws {
        try turn.sync {
            guard listener == nil else { return }
            let parameters = NWParameters.tcp
            parameters.allowLocalEndpointReuse = true
            let made = try NWListener(using: parameters, on: port)
            made.newConnectionHandler = { self.join($0) }
            made.start(queue: turn)
            listener = made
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
        let on = NWConnection(host: "127.0.0.1", port: target, using: .tcp)
        open += [from, on]
        from.start(queue: turn)
        on.start(queue: turn)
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
