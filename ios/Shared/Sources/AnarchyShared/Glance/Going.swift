// The work that goes on, out of the app: on the lock screen and in the island. As Android's (Working.kt),
// with what a conversation asks taking the place of its work.
import Foundation

/// What one of them asks, as a widget would say it.
public struct Wanting: Codable, Hashable, Sendable {
    public let approval: String
    public let title: String
    public let about: String
    /// Whether the yes sends something, and whether a yes from out of the app may answer it at all.
    public let sends: Bool
    public let answerable: Bool
}

/// The work of one conversation. The system keeps it as it was last told.
public struct Going: Codable, Hashable, Sendable {
    public let conversation: String
    public let agent: String
    public let name: String
    public let shape: String
    public let color: String
    public let title: String
    /// Who works, and at which step of how many.
    public let line: String
    public let step: Int
    public let steps: Int
    public let since: Int64?
    public let asks: Wanting?
}

/// What there is to tell. A conversation that asks is told of only when its work already was, in
/// `followed`, or goes on: a request alone is a notice.
public func goings(_ team: TeamState, _ words: any Words, followed: Set<String> = []) -> [Going] {
    guard let workspace = team.workspace else { return [] }
    let working = workspace.live.filter { $0.activity.state == "working" }
    var seen: Set<String> = []
    return (working.map(\.conversationId) + workspace.requests.map(\.conversationId)).compactMap { id -> Going? in
        let work = working.first { $0.conversationId == id }
        guard work != nil || followed.contains(id), seen.insert(id).inserted else { return nil }
        let request = workspace.requests.first { $0.conversationId == id }
        guard let agentId = request?.agentId ?? work?.activity.agentId else { return nil }
        let bot = team.agent(agentId)
        let run = workspace.runs.first { $0.conversationId == id && $0.state == "running" }
        let title = workspace.conversations.first { $0.id == id }?.title ?? ""
        let step = run.map { ", " + words.app_stepOf(min($0.step + 1, $0.steps.count), $0.steps.count) }
        return Going(
            conversation: id, agent: agentId, name: bot.name, shape: bot.shape, color: bot.color,
            title: title.isEmpty ? words.app_channelWorking : title, line: bot.name + (step ?? ""),
            step: run?.step ?? 0, steps: run?.steps.count ?? 0, since: work?.activity.since,
            asks: request.map { wanting($0, bot.name, words) })
    }
}

/// A request as it is said out of the app.
func wanting(_ request: Request, _ name: String, _ words: any Words) -> Wanting {
    let kind = request.approval.kind
    let sends = kind == sending
    return Wanting(
        approval: request.approval.id,
        title: sends ? words.mayISend : words.wants(name, words.requestNames[kind] ?? kind),
        about: request.title.isEmpty ? request.approval.target : request.title,
        sends: sends, answerable: answeredFromOutside.contains(kind))
}
