// What was made on the web or on Android and this app does not edit, or does not know, must come out of the
// phone as it went in: opening and saving is no way to lose it.
import Foundation
import Testing

@testable import AnarchyShared

private func read<Read: Decodable>(_ type: Read.Type, _ json: String) throws -> Read {
    try JSONDecoder().decode(type, from: Data(json.utf8))
}

/// Through the text an answer is kept as on the phone, and back.
private func kept<Kept: Codable>(_ one: Kept) throws -> Kept {
    try JSONDecoder().decode(Kept.self, from: try JSONEncoder().encode(one))
}

// It catches the model and the time limit a routine was given on the web being dropped by a save here.
@Test func aRoutineKeepsWhatThisPhoneDoesNotEdit() throws {
    let routine = try read(
        Routine.self,
        #"""
        {"id":"r","name":"Resumo","agentId":"lia","task":"t","on":true,"zone":"UTC","where":"same","maxMinutes":20,
         "model":{"engine":"claude","model":"m","effort":"high"},"perDay":3,"remember":true,"also":["nina"],
         "when":{"kind":"clock","days":[1],"at":"09:00"}}
        """#)

    let sent = planOf(try kept(routine))

    #expect(sent["maxMinutes"] == .number(20))
    #expect(sent["model"]?["effort"] == "high")
    #expect(sent["model"]?["engine"] == "claude")
    #expect(sent["perDay"] == .number(3))
    #expect(sent["also"] == .list(["nina"]))
}

// It catches a kind of rule this app is too old for being sent back with nothing but its name.
@Test func aRuleOfAnUnknownKindGoesBackAsItCame() throws {
    let routine = try read(
        Routine.self,
        #"{"id":"r","when":{"kind":"sunrise","offset":15,"days":[6,7]},"check":{"when":"new_check","of":"x"}}"#)

    let sent = planOf(try kept(routine))

    #expect(sent["when"]?["kind"] == "sunrise")
    #expect(sent["when"]?["offset"] == .number(15))
    #expect(sent["when"]?["days"] == .list([.number(6), .number(7)]))
    #expect(sent["check"]?["when"] == "new_check")
}

// It catches a condition, an event or a wait of a newer server losing its fields on the way back.
@Test func anAutomationWithBlocksThisPhoneDoesNotKnowLosesNothing() throws {
    let automation = try read(
        Automation.self,
        #"""
        {"id":"a","name":"n","event":"door_opened","with":{"door":"front"},"gather":"week","ask":"outside","on":true,
         "onlyIf":{"kind":"weather","above":20},
         "steps":[{"agentId":"lia","task":"t","wait":false}]}
        """#)

    let sent = plan(of: try kept(automation))

    #expect(sent["event"] == "door_opened")
    #expect(sent["with"]?["door"] == "front")
    #expect(sent["gather"] == "week")
    #expect(sent["onlyIf"]?["kind"] == "weather")
    #expect(sent["onlyIf"]?["above"] == .number(20))
}

// It catches the sending back, the time limit of a step and what a failed step does being wiped by a save here.
@Test func aFlowKeepsWhatOnlyTheWebEdits() throws {
    let flow = try read(
        SavedFlow.self,
        #"""
        {"id":"f","name":"n","onFail":{"retries":2,"hand":true},"steps":[
         {"agentId":"lia","task":"a","wait":false},
         {"agentId":"nina","task":"b","wait":false,"back":{"to":0,"times":2},
          "deadline":{"minutes":30,"then":"tell"}}]}
        """#)

    let put = Command.putFlow(
        flow.id, name: flow.name, steps: stepValues(written(spelled(try kept(flow).steps))), onFail: flow.onFail)
    let steps = put.fields["steps"]?.items ?? []

    #expect(put.fields["onFail"]?["retries"] == .number(2))
    #expect(put.fields["onFail"]?["hand"] == .flag(true))
    #expect(steps.last?["back"]?["to"] == .number(0))
    #expect(steps.last?["back"]?["times"] == .number(2))
    #expect(steps.last?["deadline"]?["minutes"] == .number(30))
    // And what the page shows before the server answers has it too.
    let shown = [flow].after([Write(command: put)])
    #expect(shown.first?.onFail == flow.onFail)
}

private func sentBack(_ to: Int) -> SendBack { SendBack(to: to, times: 2) }

private func threeSteps() -> [PathStep] {
    var steps = [PathStep(agentId: "a"), PathStep(agentId: "b"), PathStep(agentId: "c")]
    steps[2].back = sentBack(1)
    return spelled(steps)
}

// It catches a step sending back to the wrong one, or to none, after the steps move around it.
@Test func whatIsSentBackFollowsItsStep() {
    let added = addStep(threeSteps(), after: 0, PathStep(agentId: "d"))
    #expect(added[3].back == sentBack(2))

    let taken = removeStep(threeSteps(), 0)
    #expect(taken[1].back == sentBack(0))

    let gone = removeStep(threeSteps(), 1)
    #expect(gone[1].back == nil)

    // The one it went back to moved to the front, and it still comes after it.
    let moved = swapSteps(threeSteps(), 0, 1)
    #expect(moved[2].back == sentBack(0))
}

// It catches a step of the person, or one that no longer comes after where it goes back to, being refused.
@Test func whatHasNoPlaceLeftIsNotSent() {
    var steps = threeSteps()
    steps[2].agentId = nil
    steps[2].deadline = .object(["minutes": .number(5)])
    #expect(written(steps)[2].back == nil)
    #expect(written(steps)[2].deadline == nil)

    // The third became the first: there is nothing before it.
    let first = swapSteps(threeSteps(), 2, 0)
    #expect(written(first)[0].back == nil)
}

// It catches taking a step out of a flow of five at once cutting the ways past the third.
@Test func takingAStepOutKeepsEveryWayOfThoseTakenAtOnce() {
    var steps = (0..<7).map { PathStep(agentId: "bot\($0)") }
    steps[0].ways = (1...5).map { PathWay(to: $0) }
    for at in 1...5 { steps[at].ways = [PathWay(to: 6)] }
    steps[6].ways = []

    let left = removeStep(steps, 5)

    #expect(left[0].ways?.count == 5)
}
