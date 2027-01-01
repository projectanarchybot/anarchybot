// What the page of e-mail tells apart without any bot (web/src/mail/groups.ts): replies to approve, what was not
// answered, what arrived and the newsletters.
import Foundation

/// After sending what answers nothing, the person is reminded when this many days pass.
public let chaseDays = 5

/// The name and the address of "Name <address>", or nothing when it is not written so.
private func mailbox(_ written: String) -> (name: String, address: String)? {
    let written = written.trimmingCharacters(in: .whitespacesAndNewlines)
    guard written.hasSuffix(">"), let open = written.lastIndex(of: "<") else { return nil }
    let address = written[written.index(after: open)..<written.index(before: written.endIndex)]
    guard !address.contains(">") else { return nil }
    return (written[..<open].trimmingCharacters(in: .whitespaces), String(address))
}

public func addressOf(_ written: String) -> String {
    mailbox(written)?.address ?? written.trimmingCharacters(in: .whitespacesAndNewlines)
}

/// The name in "Name <address>", or what was written when there is none.
public func nameOf(_ written: String) -> String {
    let name = mailbox(written)?.name ?? ""
    return name.isEmpty ? addressOf(written) : name
}

/// A draft with the message it answers, when that is among the arrived.
public struct ReadyDraft: Sendable, Identifiable {
    public let draft: MailDraft
    public let answered: MailHead?

    public var id: String { draft.id }
}

public struct MailGroups: Sendable {
    public let ready: [ReadyDraft]
    public let waiting: [MailAwaited]
    public let arrived: [MailHead]
    public let newsletters: [MailHead]

    public var isEmpty: Bool { ready.isEmpty && waiting.isEmpty && arrived.isEmpty && newsletters.isEmpty }
}

public func groupMail(
    _ inbox: [MailHead], _ drafts: [MailDraft], _ awaited: [MailAwaited], account: String? = nil, search: String = ""
) -> MailGroups {
    let wanted = search.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
    func found(_ words: [String?]) -> Bool {
        wanted.isEmpty || words.contains { $0?.lowercased().contains(wanted) == true }
    }
    func ofAccount(_ id: String) -> Bool { account == nil || id == account }

    let messages = Dictionary(inbox.map { ($0.id, $0) }) { _, last in last }
    let answered = Set(drafts.compactMap(\.answers))
    let chased = Set(drafts.compactMap(\.inReplyTo))
    let here = inbox.filter {
        ofAccount($0.accountId) && !answered.contains($0.id) && found([$0.from.name, $0.from.address, $0.subject])
    }
    // While something is looked for, nothing stays folded away.
    let folded = { (one: MailHead) in wanted.isEmpty && !one.seen && one.newsletter && one.unsubscribe }
    let ready = drafts.map { ReadyDraft(draft: $0, answered: $0.answers.flatMap { messages[$0] }) }.filter {
        ofAccount($0.draft.accountId)
            && found($0.draft.to + [$0.draft.subject, $0.draft.text, $0.answered?.from.name, $0.answered?.subject])
    }
    let waiting = awaited.filter {
        ofAccount($0.accountId) && !chased.contains($0.messageId) && found([$0.name, $0.recipient, $0.subject])
    }
    return MailGroups(
        ready: ready, waiting: waiting, arrived: here.filter { !folded($0) }, newsletters: here.filter(folded))
}
