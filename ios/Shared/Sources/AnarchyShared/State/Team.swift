// What a screen reads: everything the app knows of the team at one moment.
import Foundation

private let owner = "owner"
private let justDone: Int64 = 600_000

/// A file on its way, or one the server did not take.
public struct Sending: Sendable, Equatable, Hashable {
    public var conversationId: String
    public var name: String
    public var failed: String?
}

/// A message that did not go: why, and what it said.
public struct Refusal: Sendable, Equatable {
    public var reason: String
    public var text: String
}

/// The answer shown as begun before the server says so.
public struct Expected: Sendable, Equatable {
    public var agentId: String
    /// The message it answers.
    public var after: String
}

/// What a bot is doing, of all there is to say the one that matters most. As web/src/lib/state.ts.
public enum BotState: String, Sendable {
    case waiting, working, thinking, done, listening, resting
}

public struct TeamState: Sendable, Equatable {
    public var link = LinkState.connecting
    /// The calls of whoever the app is: one that rings, and the one they are on anywhere.
    public var phone = Phone()
    /// The version of the server, as it said on coming in.
    public var serverVersion: String?
    public var workspace: Workspace?
    public var home: Home?
    public var conversations: [String: Conversation] = [:]
    /// Messages written here that the server has not taken.
    public var queued: Set<String> = []
    public var refused: [String: Refusal] = [:]
    public var sending: [Sending] = []
    public var expected: [String: Expected] = [:]
    /// The way this person has the program.
    public var way = OwnWay()
    /// The order of the person as the server last said it.
    var order = Arrangement()
    /// The background of the menu; nothing until the server has said it.
    public var background: Background?
    /// What the pages read, by the name of each question.
    var read: [String: Answered] = [:]
    /// Written by the pages, not yet shown by what was read.
    public var writes: [Write] = []
    /// Why the server did not take the last thing written.
    public var denied: String?

    public init() {}

    /// What was last read of a question, from the server or, meanwhile, from the device.
    public func answer<Answer>(_ question: Question<Answer>) -> Answer? {
        read[question.name]?.value as? Answer
    }

    /// The things of these questions, with what was written over them.
    public func things(_ questions: [Question<[Item]>]) -> [Item] {
        questions.flatMap { answer($0) ?? [] }.after(writes, bots: bots)
    }

    /// What the person keeps out of the lists and pinned, with what was just done here.
    public var arrangement: Arrangement { order.after(writes) }

    public var me: String { workspace?.me?.id ?? owner }

    /// As a message written here names who wrote it: nothing for the owner.
    var author: String? { me == owner ? nil : me }

    /// The name of whoever wrote, when it was not the one looking. Nothing for their own.
    public func otherPerson(_ by: String?) -> String? {
        let who = by ?? owner
        return who == me ? nil : workspace?.people.first { $0.id == who }?.name
    }

    /// Whether the person only looks: the server takes nothing from them that changes the team.
    public var watches: Bool { workspace?.me?.role == "viewer" }

    /// Whether this may be who looks after the server: until the server says otherwise, it may, and nothing said
    /// of who reads is the owner of a server of one person.
    public var owns: Bool { workspace?.me.map { $0.role.isEmpty || $0.role == owner } ?? true }

    /// Who the settings are drawn for.
    public var who: Who {
        Who(
            owns: owns, manages: owns || workspace?.me?.role == "admin", participates: !watches, advanced: advanced,
            voice: workspace?.voice != nil, assistant: assistantId != nil, browser: workspace?.browser == true)
    }

    /// Who can still be talked to, the person's assistant first.
    public var bots: [Agent] {
        let main = assistantId
        let all = workspace?.agents.filter { !$0.removed } ?? []
        return all.filter { $0.id == main } + all.filter { $0.id != main }
    }

    private var mode: Mode? { workspace?.modes.first { $0.personId == me } }

    public var assistantId: String? { mode?.assistantId }

    public var advanced: Bool { mode?.advanced == true }

    public var myName: String {
        if let called = home?.callsMe, !called.isEmpty { return called }
        return mode?.callsMe ?? workspace?.people.first { $0.id == me }?.name ?? ""
    }

    /// The messages on screen: with the answer that is certain to come, before the server says it.
    public func messages(of conversationId: String) -> [Message] {
        let messages = conversations[conversationId]?.messages ?? []
        guard link == .online, let one = expected[conversationId] else { return messages }
        return messages + [Message(id: "expected", agentId: one.agentId, at: messages.last?.at ?? 0, open: true)]
    }

    /// What a bot at work is at: its step, or else the subject. As `atIt` of the web.
    public func atIt(_ words: any Words, _ agentId: String) -> String? {
        let working = workspace?.live.first { $0.activity.agentId == agentId && $0.activity.state == "working" }
        guard let working else { return nil }
        return working.activity.step.map { words.doing($0) }
            ?? workspace?.conversations.first { $0.id == working.conversationId }?.title
    }

    /// The conversation a bot waits or works in.
    public func busyIn(_ agentId: String) -> String? {
        workspace?.requests.first { $0.agentId == agentId }?.conversationId
            ?? workspace?.live.first { $0.activity.agentId == agentId }?.conversationId
    }

    public func agent(_ id: String) -> Agent {
        workspace?.agents.first { $0.id == id } ?? Agent(id: id)
    }

    public func stateOf(_ agentId: String, now: Int64) -> BotState {
        guard let workspace else { return .resting }
        if workspace.requests.contains(where: { $0.agentId == agentId }) { return .waiting }
        let working = workspace.live.lazy.map(\.activity).first { $0.agentId == agentId && $0.state == "working" }
        if let working { return working.step != nil || working.writing ? .working : .thinking }
        if let freeSince = agent(agentId).freeSince, now - freeSince < justDone { return .done }
        return assistantId == agentId ? .listening : .resting
    }

    /// Who answers, where that is certain: one bot is called, or there is only one, and it has nothing else
    /// to do. Where the server still chooses, or the turn waits, it says so itself.
    func certainAnswerer(_ conversationId: String, _ text: String) -> String? {
        guard link == .online, let conversation = conversations[conversationId] else { return nil }
        let called = bots.filter { text.contains("@\($0.name)") }.map(\.id)
        let answering = called.isEmpty ? conversation.agentIds : called
        guard answering.count == 1, let only = answering.first else { return nil }
        let busy =
            conversation.activities.contains { ["working", "waiting", "queued"].contains($0.state) }
            || workspace?.live.contains { $0.activity.agentId == only && $0.activity.state == "working" } == true
        return busy ? nil : only
    }
}
