// What an event makes of a conversation.

extension Conversation {
    /// The conversation after the event, or nothing when it was deleted.
    func after(_ event: Event) -> Conversation? {
        var next = self
        switch event {
        case .whole(let conversation): return conversation
        case .removed: return nil
        case .team(let agentIds): next.agentIds = agentIds
        case .title(let title): next.title = title
        case .gone(let messageId): next.messages.removeAll { $0.id == messageId }
        case .said(let message): next.say(message)
        case .text(let messageId, let text): next.change(messageId) { if $0.open { $0.text += text } }
        case .stepped(let messageId, let step): next.change(messageId) { $0.put(step) }
        case .asks(let messageId, let approval): next.change(messageId) { $0.approval = approval }
        case .closed(let messageId, let suggested): next.close(messageId, next: suggested)
        case .marked(let messageId, let readBy): next.change(messageId) { $0.readBy = readBy }
        case .activities(let activities): next.activities = activities
        case .attachments(let attachments): next.attachments = attachments
        case .serviceOffers(let offers, _): next.serviceOffers = offers
        case .calls(let calls): next.calls = calls
        case .meetings(let meetings): next.meetings = meetings
        case .other: break
        }
        return next
    }

    /// The person's own message is on screen before the server says it, so it is added once.
    mutating func say(_ message: Message) {
        if !messages.contains(where: { $0.id == message.id }) { messages.append(message) }
    }

    /// Events are nearly always about the latest messages.
    private mutating func change(_ messageId: String, _ how: (inout Message) -> Void) {
        if let at = messages.lastIndex(where: { $0.id == messageId }) { how(&messages[at]) }
    }

    /// An answer that ended before saying or doing anything is nothing to show.
    private mutating func close(_ messageId: String, next: String?) {
        guard let at = messages.lastIndex(where: { $0.id == messageId }) else { return }
        let message = messages[at]
        if message.text.isEmpty && message.steps.isEmpty && message.approval == nil {
            messages.remove(at: at)
        } else {
            messages[at].open = false
            messages[at].next = next
        }
    }
}

extension Message {
    fileprivate mutating func put(_ step: Step) {
        if let at = steps.firstIndex(where: { $0.id == step.id }) {
            steps[at] = step
        } else {
            steps.append(step)
        }
    }
}
