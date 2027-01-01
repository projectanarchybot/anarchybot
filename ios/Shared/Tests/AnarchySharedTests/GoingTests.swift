// The work that goes on, as the lock screen and the island are told of it: which conversations, what is
// said of each and when one that asks something takes over.
import Foundation
import Testing

@testable import AnarchyShared

private let since: Int64 = 1_000

private func team(
    live: [Live] = [], requests: [Request] = [], runs: [FlowRun] = [], title: String = "Comparar preços"
) -> TeamState {
    var state = TeamState()
    state.workspace = Workspace(
        me: Me(id: "owner"), agents: [Agent(id: "nina", name: "Nina")],
        conversations: [ConversationSummary(id: "c", title: title, agentIds: ["nina"])],
        requests: requests, live: live, runs: runs)
    return state
}

private func working(_ agent: String = "nina") -> Live {
    Live(conversationId: "c", activity: Activity(agentId: agent, state: "working", since: since))
}

private func asks(_ kind: String) -> Request {
    Request(
        conversationId: "c", messageId: "m", agentId: "nina", title: "Resposta para a escola",
        approval: Approval(id: "a", kind: kind, target: "alvo"))
}

private let words = PtWords()

@Test func workIsToldWithItsStepAndSinceWhen() throws {
    let step = RunStep(agentId: "nina")
    let run = FlowRun(id: "r", conversationId: "c", state: "running", step: 1, steps: [step, step, step])
    let going = try #require(goings(team(live: [working()], runs: [run]), words).first)
    #expect(going.title == "Comparar preços")
    #expect(going.line == "Nina, \(words.app_stepOf(2, 3))")
    #expect(going.step == 1 && going.steps == 3)
    #expect(going.since == since)
    #expect(going.asks == nil)
}

@Test func aConversationIsToldOnceHoweverManyWorkInIt() {
    #expect(goings(team(live: [working(), working("lia")]), words).count == 1)
}

@Test func withoutATitleItIsWorkInProgress() {
    #expect(goings(team(live: [working()], title: ""), words).first?.title == words.app_channelWorking)
}

@Test func nothingAtWorkIsNothingToTell() {
    #expect(goings(team(), words).isEmpty)
    #expect(goings(TeamState(), words).isEmpty)
}

@Test func workThatCameToAskKeepsItsPlace() throws {
    let asking = team(requests: [asks("press")])
    let going = try #require(goings(asking, words, followed: ["c"]).first)
    let asked = try #require(going.asks)
    #expect(asked.title == words.mayISend)
    #expect(asked.about == "Resposta para a escola")
    #expect(asked.approval == "a" && asked.sends && asked.answerable)
    // Without its work having been followed, a request is a notice and nothing more.
    #expect(goings(asking, words).isEmpty)
}

@Test func aRequestThatIsOnlyAnsweredInTheAppHasNoYes() {
    let going = goings(team(requests: [asks("money")]), words, followed: ["c"]).first
    #expect(going?.asks?.answerable == false)
}

@Test func whatIsSaidToBePutOnTheListIsOnePress() {
    let entries = [Item(id: "1", kind: "entry", list: "Mercado", title: "Leite")]
    let act = Act.listed(" Pão\nCafé ", on: entries, words)
    #expect(act.deed == .add && act.kind == "entry" && act.list == "Mercado")
    #expect(act.title == "Pão\nCafé")
    #expect(act.key == Act.listed("Pão\nCafé", on: entries, words).key)
    #expect(Act.listed("Pão", on: [], words).list == words.things_shoppingList)
}
