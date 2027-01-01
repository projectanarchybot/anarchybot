// What the page of routines makes of them: what is sent, what shows before the server answers and how one is told.
import Foundation
import Testing

@testable import AnarchyShared

private func saoPaulo() throws -> Calendar {
    var found = Calendar(identifier: .gregorian)
    found.timeZone = try #require(TimeZone(identifier: "America/Sao_Paulo"))
    return found
}

// It catches a new routine sending what the server refuses: an empty check, or days on one that is called.
@Test func whatIsAbsentOfARoutineIsNotSent() {
    var routine = newRoutine("r", zone: "UTC")
    routine.when = startOf("call")
    let sent = planOf(routine)

    #expect(sent["check"] == nil)
    #expect(sent["watch"] == nil)
    #expect(sent["onlyNews"] == nil)
    #expect(sent["when"] == .object(["kind": "call"]))
    #expect(sent["where"] == "same")
}

// It catches the switch of a card losing when it runs next, or a removed one staying on the page.
@Test func aChangeShowsAtOnceAndKeepsWhatOnlyTheServerKnows() {
    var before = newRoutine("r", zone: "UTC")
    before.next = 5
    var off = before
    off.on = false
    off.next = nil
    var put = Command.putRoutine(planOf(off))
    put.written = "w"

    let after = [before].after([Write(command: put)])

    let on = after.map { $0.on }
    #expect(on == [false])
    #expect(after.first?.next == 5)
    #expect([before].after([Write(command: .removeRoutine("r"))]).isEmpty)
}

// It catches the ready ones telling the wrong day, or a next run far away being told as today.
@Test func whenItRunsIsSaidInWords() throws {
    let (w, pages) = (words(for: "pt"), pageWords(for: "pt"))
    let calendar = try saoPaulo()
    let now = try #require(Days.date("2027-01-01", calendar))
    var routine = newRoutine("r", zone: "UTC")
    routine.next = Days.moment("2027-01-02", "09:00", calendar)

    #expect(briefWhen(w, pages, routine.when) == "\(pages.routinesPage_workdays), 9:00")
    #expect(standing(w, pages, routine, now: now, calendar: calendar).said.hasSuffix("09:00"))
    routine.on = false
    #expect(standing(w, pages, routine, now: now, calendar: calendar).said == pages.routinesPage_paused)
}

// It catches "1.204,50" read as one real, or a price with only its cents typed being lost.
@Test func anAmountIsReadAsItWasTyped() {
    #expect(centsOf("1.204,50") == 120_450)
    #expect(centsOf("1,204.50") == 120_450)
    #expect(centsOf("32") == 3200)
    #expect(centsOf("R$ 7,5") == 750)
    #expect(centsOf("nada") == nil)
}

// It catches a plan sent with what the person did not choose, or without what sets it off.
@Test func thePlanOfAnAutomationHasOnlyWhatWasChosen() {
    var made = newAutomation("a", ready: 2, pageWords(for: "pt"))

    let sent = plan(of: made)
    #expect(sent["with"]?["kind"]?.string == "bill")
    #expect(sent["missing"] == nil && sent["gather"] == nil)

    made.filters = [:]
    #expect(plan(of: made)["with"] == nil)
}

// It catches a way that leads to the wrong step after one is taken out, or a plain line sent as a path.
@Test func takingAStepOutKeepsTheWaysLeadingWhereTheyDid() {
    let line = spelled([PathStep(agentId: "a"), PathStep(agentId: "b"), PathStep(agentId: "c")])

    let plain = written(line).allSatisfy { $0.ways == nil }
    #expect(plain)
    #expect(removeStep(line, 1).first?.ways == [PathWay(to: 1)])

    let forked = addWay(line, from: 0, PathStep(agentId: "d"))
    let (bots, ways) = (forked.map { $0.agentId }, forked[0].ways?.map { $0.to })
    let joined = removeWay(forked, from: 0, 1).map { $0.agentId }
    #expect(bots == ["a", "b", "d", "c"])
    #expect(ways == [1, 2])
    #expect(joined == ["a", "b", "c"])
}
