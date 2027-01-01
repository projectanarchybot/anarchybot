// A flow as a path: its steps and the ways between them. A way only leads to a later step, by position, so
// everything here reads the steps once, from the first (web/src/flows/path.ts).

/// The most steps a flow has, and ways out of a step.
public let mostSteps = 12
public let mostWays = 3
/// The most steps the web begins at once out of one, which asks for no condition.
private let mostAtOnce = 5

private func chooses(_ ways: [PathWay]) -> Bool {
    ways.count > 1 && ways.contains { $0.condition != nil }
}

/// Where a step leads when nothing is said: to the one after it.
private func nextInLine(_ position: Int, _ count: Int) -> [PathWay] {
    position + 1 < count ? [PathWay(to: position + 1)] : []
}

private func out(_ step: PathStep) -> [PathWay] {
    step.ways ?? []
}

private func leading(_ step: PathStep, _ ways: [PathWay]?) -> PathStep {
    var next = step
    next.ways = ways
    return next
}

/// The step with where it sends back to moved by `moved`, or sending nowhere where that says nothing.
private func sending(_ step: PathStep, _ moved: (Int) -> Int?) -> PathStep {
    var next = step
    next.back = step.back.flatMap { back in moved(back.to).map { SendBack(to: $0, times: back.times) } }
    return next
}

/// The steps a path goes through before it reaches `step`.
private func before(_ steps: [PathStep], _ step: Int) -> Set<Int> {
    var found: Set = [step]
    for position in stride(from: step - 1, through: 0, by: -1)
    where out(steps[position]).contains(where: { found.contains($0.to) }) {
        found.insert(position)
    }
    found.remove(step)
    return found
}

/// Without what a change left with no place: the time and the sending back of a step of the person, and a
/// sending back to a step it no longer comes after.
private func fitting(_ steps: [PathStep], _ position: Int) -> PathStep {
    var step = steps[position]
    guard step.agentId != nil else {
        step.back = nil
        step.deadline = nil
        return step
    }
    let earlier = before(steps, position)
    return sending(step) { earlier.contains($0) && steps[$0].agentId != nil ? $0 : nil }
}

/// With every way written out, as it is changed on screen.
public func spelled(_ steps: [PathStep]) -> [PathStep] {
    steps.enumerated().map { at, step in leading(step, step.ways ?? nextInLine(at, steps.count)) }
}

/// As it is sent: a plain line says nothing of its ways, and one way alone says no "if".
public func written(_ steps: [PathStep]) -> [PathStep] {
    steps.indices.map { at in
        let step = fitting(steps, at)
        let kept = out(step).count > 1 ? out(step) : out(step).map { PathWay(to: $0.to) }
        return leading(step, kept == nextInLine(at, steps.count) ? nil : kept)
    }
}

/// Every way that leads at or past `from` moves by `by`.
private func shifted(_ ways: [PathWay], from: Int, by: Int) -> [PathWay] {
    ways.map { $0.to >= from ? PathWay(to: $0.to + by, condition: $0.condition) : $0 }
}

/// Makes room at `position`, with every way still leading where it did.
private func opened(_ steps: [PathStep], at position: Int) -> [PathStep] {
    steps.map { step in
        sending(leading(step, shifted(out(step), from: position, by: 1))) { $0 >= position ? $0 + 1 : $0 }
    }
}

/// Puts a step between `after` and wherever it led.
public func addStep(_ steps: [PathStep], after: Int, _ step: PathStep) -> [PathStep] {
    let position = after + 1
    var next = opened(steps, at: position)
    let before = next[after]
    next[after].ways = [PathWay(to: position)]
    next.insert(leading(step, before.ways), at: position)
    return next
}

/// One way more out of `from`, to a new step that goes on where the first of them does.
public func addWay(_ steps: [PathStep], from: Int, _ step: PathStep) -> [PathStep] {
    let ways = out(steps[from])
    guard let last = ways.map(\.to).max() else { return addStep(steps, after: from, step) }
    let position = last + 1
    var next = opened(steps, at: position)
    let onward = out(next[out(next[from])[0].to]).filter { $0.to > position }
    next[from].ways = out(next[from]) + [PathWay(to: position)]
    next.insert(leading(step, onward), at: position)
    return next
}

/// Takes a step out: whoever led to it leads where it did.
public func removeStep(_ steps: [PathStep], _ gone: Int) -> [PathStep] {
    let onward = out(steps[gone])
    let around = { (ways: [PathWay]) -> [PathWay] in
        let led = ways.flatMap { way -> [PathWay] in
            if way.to != gone { return [way] }
            if onward.count == 1 { return [PathWay(to: onward[0].to, condition: way.condition)] }
            return ways.count == 1 ? onward : []
        }
        var seen: Set<Int> = []
        let once = led.filter { seen.insert($0.to).inserted }
        let most = chooses(once) ? mostWays : mostAtOnce
        return shifted(Array(once.prefix(most)), from: gone + 1, by: -1)
    }
    return steps.enumerated().filter { $0.offset != gone }.map { _, step in
        sending(leading(step, around(out(step)))) { $0 == gone ? nil : $0 > gone ? $0 - 1 : $0 }
    }
}

/// Changes what two steps do, leaving the ways where they are.
public func swapSteps(_ steps: [PathStep], _ a: Int, _ b: Int) -> [PathStep] {
    let swapped = { (to: Int) -> Int in to == a ? b : to == b ? a : to }
    return steps.indices.map { at in sending(leading(steps[swapped(at)], steps[at].ways), swapped) }
}

/// Takes a way out, with the steps that only it led to.
public func removeWay(_ steps: [PathStep], from: Int, _ at: Int) -> [PathStep] {
    var next = steps
    next[from].ways = out(steps[from]).enumerated().filter { $0.offset != at }.map(\.element)
    while true {
        let reached = Set(next.flatMap { out($0).map(\.to) }).union([0])
        guard let lost = next.indices.first(where: { !reached.contains($0) }) else { return next }
        next = removeStep(next, lost)
    }
}

/// The column the run is at, and how many there are, both counted from 1. A column is how far a step is from
/// the start by the longest way there.
public func progressOf(_ run: FlowRun) -> (at: Int, of: Int) {
    var columns = Array(repeating: 0, count: run.steps.count)
    for (at, step) in run.steps.enumerated() {
        for way in step.ways where columns.indices.contains(way.to) {
            columns[way.to] = max(columns[way.to], columns[at] + 1)
        }
    }
    let here = columns.indices.contains(run.step) ? columns[run.step] : 0
    return (here + 1, (columns.max() ?? 0) + 1)
}

/// The ready ones: who does each step, a bot the person is asked for or nobody for the person, and the ways
/// of those that do not just go on to the next.
public let flowExamples: [(color: String, bots: [Bool], ways: [Int: [Int]])] = [
    ("yellow", [true, true, false, true, true], [1: [2, 3], 2: [4]]),
    ("pink", [true, false, true], [:]),
    ("blue", [true, true], [:]),
]

/// The name and the steps of a ready one, told column by column: titles and what is done.
public func sampleWords(_ pages: any PageWords, _ at: Int) -> (name: String, titles: [String], tasks: [String]) {
    switch at {
    case 0:
        (pages.flows_samples_trip_name, pages.flows_samples_trip_steps_0, pages.flows_samples_trip_steps_1)
    case 1:
        (
            pages.flows_samples_birthday_name, pages.flows_samples_birthday_steps_0,
            pages.flows_samples_birthday_steps_1
        )
    default:
        (pages.flows_samples_month_name, pages.flows_samples_month_steps_0, pages.flows_samples_month_steps_1)
    }
}

/// A new flow, which begins with a bot the person chooses, or a ready one taken by its place.
public func newFlow(_ id: String, ready: Int? = nil, _ pages: any PageWords) -> SavedFlow {
    guard let at = ready, flowExamples.indices.contains(at) else {
        return SavedFlow(id: id, steps: [PathStep(agentId: "")])
    }
    let example = flowExamples[at]
    let words = sampleWords(pages, at)
    let conditions = pages.flows_samples_trip_ifs
    let steps = example.bots.enumerated().map { position, bot in
        let ways = example.ways[position].map { targets in
            targets.enumerated().map { way, next in
                PathWay(to: next, condition: targets.count > 1 ? picked(conditions, way) : nil)
            }
        }
        return PathStep(
            agentId: bot ? "" : nil, task: picked(words.tasks, position) ?? "", title: picked(words.titles, position),
            ways: ways)
    }
    return SavedFlow(id: id, name: words.name, steps: steps)
}

extension [SavedFlow] {
    /// As they will be once what was written is done.
    public func after(_ writes: [Write]) -> [SavedFlow] {
        writes.reduce(self) { list, write in
            let fields = write.command.fields
            let id = fields["id"]?.string
            switch write.command.type {
            case "removeFlow":
                return list.filter { $0.id != id }
            case "acceptFlow":
                return list.map { one in
                    var next = one
                    if next.id == id { next.proposed = false }
                    return next
                }
            case "putFlow":
                guard let put = Value.object(fields).read(SavedFlow.self) else { return list }
                guard let at = list.firstIndex(where: { $0.id == put.id }) else { return list + [put] }
                var next = list
                next[at] = put
                return next
            default:
                return list
            }
        }
    }
}
