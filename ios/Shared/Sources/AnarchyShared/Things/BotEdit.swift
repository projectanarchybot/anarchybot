// What the page of a bot changes in its profile, which goes back as it came (web/src/agents).
import Foundation

/// How much the limit goes up or down at a touch, in dollars.
public let limitStep = 5.0

/// How deep one bot may ask another, as web/src/lib/protocol.ts says.
public let deepestAsk = 3

/// The three ways of talking, each a manner and a length (web/src/agents/talk.ts).
public let talks: [(key: String, manner: String, length: String)] = [
    ("short", "direct", "short"), ("explained", "close", "complete"), ("warm", "close", "medium"),
]

public func talkOf(_ length: String) -> String {
    talks.first { $0.length == length && $0.key != "warm" }?.key ?? "warm"
}

/// Stepping down past the last step takes the limit away.
public func stepped(_ limit: Double?, by step: Double) -> Double? {
    let next = (limit ?? 0) + step
    return next > 0 ? next : nil
}

/// When a pause until tomorrow ends, as web/src/care/hours.ts counts it.
public func tomorrowMorning(_ now: Date = Date(), _ calendar: Calendar = .current) -> Int64 {
    let tomorrow = Days.adding(1, to: Days.text(now, calendar), calendar)
    return Days.moment(tomorrow, "07:00", calendar) ?? 0
}

extension Value {
    /// This object with one field changed, or taken out.
    public func setting(_ name: String, _ value: Value?) -> Value {
        var found = fields
        found[name] = value
        return .object(found)
    }
}

private func names(_ team: Value) -> [String] {
    (team["calls"]?.items ?? []).compactMap(\.string)
}

/// Who a bot may ask. None chosen means anyone.
public func called(_ team: Value, others: [String]) -> Set<String> {
    let calls = names(team)
    return Set(calls.isEmpty ? others : calls)
}

/// The team of a bot after one of the others is turned on or off. Taking the last one out stops it from asking.
public func calling(_ team: Value, _ agentId: String, on: Bool, others: [String]) -> Value {
    var next = called(team, others: others)
    if on { next.insert(agentId) } else { next.remove(agentId) }
    let kept = others.filter(next.contains)
    if kept.isEmpty {
        return team.setting("delegates", false).setting("calls", .list([]))
    }
    return team.setting("calls", .list(kept.count == others.count ? [] : kept.map(Value.text)))
}

/// Who runs a bot, as its page chooses: the program, or `@id` of another tool.
public func runnerOf(engine: String, model: String) -> String {
    engine == "acp" ? String(model.prefix { $0 != ":" }) : engine
}

/// The profile after another one runs it. A model belongs to one program.
public func running(_ profile: Value, by runner: String, models: Models) -> Value {
    let chosen: (engine: String, model: String) =
        switch runner {
        case "claude": (runner, models.claude.first ?? "")
        case "codex": (runner, models.codex.first ?? "")
        default: ("acp", "\(runner):")
        }
    return profile.setting("engine", .text(chosen.engine)).setting("model", .text(chosen.model))
}

/// The models of who runs it, the one it has always among them. `ownChoice` names leaving it to the tool.
public func modelChoices(_ models: Models, runner: String, model: String, ownChoice: String)
    -> [(value: String, text: String)]
{
    let listed: [(value: String, text: String)] =
        switch runner {
        case "claude": models.claude.map { ($0, $0) }
        case "codex":
            models.codex.map { ($0, $0) }
                + models.providers.flatMap { service in
                    service.models.map { ("@\(service.id):\($0)", "\(service.name) · \($0)") }
                }
        default:
            models.tools.filter { "@\($0.id)" == runner }.flatMap { tool in
                [("\(runner):", ownChoice)] + tool.models.map { ("\(runner):\($0)", $0) }
            }
        }
    return listed.contains { $0.value == model } ? listed : [(value: model, text: model)] + listed
}
