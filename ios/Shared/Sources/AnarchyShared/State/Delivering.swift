// Takes what was shared to the server: the files first, then what is said of them. Whatever did not go stays on the
// device and is taken again.
import Foundation

private let pause = Duration.milliseconds(200)

public enum Delivery: Sendable, Equatable {
    case sent
    /// The server was not reached: it is kept, and goes later.
    case waits
    /// The server does not take it, and why.
    case refused(String)
}

extension Session {
    public func deliver(
        _ parcel: Parcel, from shelf: Shelf, _ words: any Words, _ pages: any PageWords,
        patience: Duration = .seconds(20)
    ) async -> Delivery {
        guard await reached(patience) else { return .waits }
        // It was shared by who was looking then, and goes as nobody else.
        guard state.me == parcel.person, !state.watches else { return .refused("role") }
        if parcel.choice == .keep { return await keep(parcel, from: shelf, pages) }
        for (name, file) in shelf.files(of: parcel) {
            if let failed = whyNot(await upload(parcel.conversationId, name: name, file: file)) { return failed }
        }
        let said = parcel.written(words)
        let command =
            parcel.existing
            ? Commands.send(parcel.conversationId, messageId: parcel.messageId, text: said)
            : Commands.create(parcel.conversationId, agentIds: parcel.bots, messageId: parcel.messageId, text: said)
        guard let reply = await ask(command, within: patience) else { return .waits }
        return reply.error == nil ? .sent : .refused(reply.reason)
    }

    private func keep(_ parcel: Parcel, from shelf: Shelf, _ pages: any PageWords) async -> Delivery {
        for (name, file) in shelf.files(of: parcel) {
            if let failed = whyNot(await keepDocument(name, file: file)) { return failed }
        }
        let text = sharedText([parcel.note, parcel.text])
        if text.isEmpty { return .sent }
        let name = noteName(text, pages)
        guard let file = try? shelf.room(for: parcel.id, at: parcel.files.count).appending(path: name),
            (try? Data(text.utf8).write(to: file)) != nil
        else { return .waits }
        return whyNot(await keepDocument(name, file: file)) ?? .sent
    }

    /// Why a file did not go, or nothing when the server has it: 201 is kept, 200 was kept already.
    private func whyNot(_ status: Int?) -> Delivery? {
        guard let status else { return .waits }
        return status == 200 || status == 201 ? nil : .refused(String(status))
    }

    private func reached(_ patience: Duration) async -> Bool {
        let until = ContinuousClock.now + patience
        while state.link != .online || state.workspace == nil {
            if ContinuousClock.now >= until { return false }
            guard (try? await Task.sleep(for: pause)) != nil else { return false }
        }
        return true
    }
}
