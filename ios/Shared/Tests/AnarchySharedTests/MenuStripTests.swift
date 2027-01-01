// The order of the apps of the menu and where each step of a flow stands. It catches an app put in the wrong
// place of the menu, and a flow that is over shown as still at a step.
import Foundation
import Testing

@testable import AnarchyShared

@Test func beforeThePersonChoosesTheMenuHasThoseThatStartInIt() {
    let bar = inBar(advanced: false, chosen: [])

    #expect(bar.contains("conversas"))
    #expect(bar.contains("rotinas"))
    #expect(!bar.contains("listas"))
    // Only exists with everything shown.
    #expect(!bar.contains("uso"))
    #expect(inBar(advanced: true, chosen: []).contains("uso"))
}

@Test func theMenuKeepsTheOrderChosenAndTheRestOfTheBar() {
    let bar = inBar(advanced: false, chosen: ["listas", "conversas"])

    #expect(bar == ["inicio", "listas", "conversas", "apps"])
    #expect(menuOf(["listas", "conversas"]) == ["listas", "conversas"])
}

// It goes before the first one the list of all has after it.
@Test func anAppTakenIntoTheMenuGoesToItsPlace() {
    #expect(placeInMenu("rotinas", chosen: ["conversas", "agenda"]) == "agenda")
    #expect(placeInMenu("uso", chosen: ["conversas", "agenda"]) == nil)
}

private func run(_ state: String, _ steps: [RunStep]) -> FlowRun {
    FlowRun(id: "r", name: "Viagem", state: state, steps: steps)
}

@Test func aWayTheRunDidNotGoHasNoPlaceInWhereItStands() {
    let words = words(for: "pt")
    let found = stripOf(
        run(
            "running",
            [
                RunStep(agentId: "a", task: "um", state: "done"), RunStep(agentId: "a", task: "x", state: "notTaken"),
                RunStep(agentId: "b", task: "dois", title: "Dois", state: "doing"),
            ]), words)

    #expect(found.map(\.label) == ["um", "Dois"])
    #expect(found.map(\.state) == ["done", "now"])
    #expect(found.last?.sub == words.strip_now)
}

@Test func aFlowThatFailedSaysItAtTheStepItStoppedIn() {
    let words = words(for: "pt")

    let found = stripOf(run("failed", [RunStep(agentId: "a", task: "um", state: "doing")]), words)

    #expect(found.map(\.sub) == [words.strip_failed])
}

// What it waits for before starting is the person, who comes before it.
@Test func whatAsksThePersonFirstShowsThemBeforeIt() {
    let words = words(for: "pt")

    let found = stripOf(run("running", [RunStep(agentId: "a", task: "um", state: "waiting", wait: true)]), words)

    #expect(found.map(\.agentId) == [nil, "a"])
    #expect(found.map(\.waiting) == [true, false])
    #expect(found.map(\.sub) == [words.strip_waiting, words.strip_later])
}
