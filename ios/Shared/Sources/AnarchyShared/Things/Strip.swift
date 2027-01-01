// Where each step of a flow that runs stands, as web/src/flows/flow.ts draws it from left to right.

public struct StripStep: Sendable, Equatable {
    /// Nothing for a step of the person.
    public var agentId: String?
    public var label: String
    public var sub: String
    /// `done`, `now` or `later`.
    public var state: String
    public var waiting: Bool
}

private func markOf(_ state: String) -> String {
    switch state {
    case "done": "done"
    case "doing", "waiting": "now"
    default: "later"
    }
}

public func stripOf(_ run: FlowRun, _ words: any Words) -> [StripStep] {
    // A way the run did not go has no place in where it stands.
    run.steps.filter { $0.state != "notTaken" }.flatMap { step -> [StripStep] in
        let label = step.title ?? step.task
        let state = markOf(step.state)
        let waiting = step.state == "waiting"
        // A flow that is over did not get past this step, and says so instead of claiming it is at it.
        let over: String? =
            state == "now" && run.state != "running"
            ? (run.state == "failed" ? words.strip_failed : words.strip_stopped) : nil
        let said = state == "done" ? words.strip_done : state == "now" ? words.strip_now : words.strip_later
        let sub = over ?? (waiting ? words.strip_waiting : said)
        guard let agentId = step.agentId else {
            let theirs = state == "later" ? words.strip_yourTurn : sub
            return [StripStep(label: label, sub: theirs, state: state, waiting: waiting)]
        }
        let own = StripStep(agentId: agentId, label: label, sub: sub, state: state, waiting: waiting && !step.wait)
        guard step.wait else { return [own] }
        // What it waits for before starting is the person, who comes before it.
        if waiting {
            let asked = over ?? words.strip_waiting
            return [
                StripStep(label: words.strip_approve, sub: asked, state: state, waiting: true),
                StripStep(agentId: agentId, label: label, sub: words.strip_later, state: "later", waiting: false),
            ]
        }
        let before = state == "later" ? "later" : "done"
        let told = state == "later" ? words.strip_yourTurn : words.strip_done
        return [StripStep(label: words.strip_approve, sub: told, state: before, waiting: false), own]
    }
}
