// The consumption of a month and the windows of the accounts, worked out as the web does (web/src/usage,
// web/src/limits). What is absent stays unknown: never 0% nor 100%.

/// What the month ends at, keeping the pace of the days so far. The first ones say too little.
public func forecast(spent: Double, today: Int, length: Int) -> Double? {
    today > 3 ? (spent / Double(today) * Double(length)).rounded() : nil
}

/// The lines of who consumed, with the bots no longer there added into one, under an empty id.
public func spentBy(_ usage: [AgentUsage], gone: (String) -> Bool) -> [AgentUsage] {
    let deleted = usage.filter { gone($0.agentId) }
    let present = usage.filter { !gone($0.agentId) }
    if deleted.isEmpty { return present }
    // Their limits no longer hold anyone.
    let rest = AgentUsage(
        agentId: "", turns: deleted.reduce(0) { $0 + $1.turns }, spentUsd: deleted.reduce(0) { $0 + $1.spentUsd },
        estimated: deleted.contains { $0.estimated }, unpriced: deleted.contains { $0.unpriced })
    return present + [rest]
}

/// The whole percent still to use.
public func leftOf(_ window: LimitWindow) -> Int? {
    window.usedPercent.map { max(0, Int((100 - $0).rounded())) }
}

/// `red` with nothing left, `orange` when it would run out before it renews, `green` otherwise.
public func toneOf(_ window: LimitWindow) -> String {
    if leftOf(window) == 0 { return "red" }
    return window.runsOutAt == nil ? "green" : "orange"
}

/// The part of the window, from 0 to 1, that is still to go before it renews.
public func timeLeft(_ window: LimitWindow, now: Int64) -> Double? {
    guard let resetsAt = window.resetsAt, let minutes = window.minutes, minutes > 0 else { return nil }
    return min(1, max(0, Double(resetsAt - now) / (Double(minutes) * 60_000)))
}
