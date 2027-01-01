// What the pages of the bots, of the month, of the accounts and of the people work out before they draw.
import Foundation
import Testing

@testable import AnarchyShared

private func calendar() throws -> Calendar {
    var found = Calendar(identifier: .gregorian)
    found.timeZone = try #require(TimeZone(identifier: "America/Sao_Paulo"))
    return found
}

// A window nobody answered about must not read as nothing used, nor as all of it.
@Test func whatIsLeftOfAnUnknownWindowStaysUnknown() {
    #expect(leftOf(LimitWindow()) == nil)
    #expect(leftOf(LimitWindow(usedPercent: 38.4)) == 62)
    #expect(leftOf(LimitWindow(usedPercent: 130)) == 0)
}

@Test func theToneOfAWindowIsRedAtTheEndAndOrangeWhenItWouldRunOut() {
    #expect(toneOf(LimitWindow(usedPercent: 100, runsOutAt: 5)) == "red")
    #expect(toneOf(LimitWindow(usedPercent: 60, runsOutAt: 5)) == "orange")
    #expect(toneOf(LimitWindow()) == "green")
}

@Test func theMarkOfTheTimeLeftStaysInsideTheBar() {
    let window = LimitWindow(minutes: 10, resetsAt: 600_000)
    #expect(timeLeft(window, now: 300_000) == 0.5)
    #expect(timeLeft(window, now: 900_000) == 0)
    #expect(timeLeft(window, now: -900_000) == 1)
    #expect(timeLeft(LimitWindow(minutes: 0, resetsAt: 1), now: 0) == nil)
}

// The first days of a month say too little to tell where it ends.
@Test func theMonthIsForecastOnlyAfterItsFirstDays() {
    #expect(forecast(spent: 3, today: 3, length: 30) == nil)
    #expect(forecast(spent: 10, today: 5, length: 31) == 62)
}

@Test func theBotsThatAreGoneAreOneLineOfTheMonth() {
    let usage = [
        AgentUsage(agentId: "lia", turns: 2, spentUsd: 1),
        AgentUsage(agentId: "x", turns: 1, spentUsd: 2, estimated: true, limitUsd: 9),
        AgentUsage(agentId: "y", turns: 4, spentUsd: 3, unpriced: true),
    ]

    let lines = spentBy(usage) { $0 != "lia" }

    #expect(lines.map(\.agentId) == ["lia", ""])
    #expect(lines.last == AgentUsage(agentId: "", turns: 5, spentUsd: 5, estimated: true, unpriced: true))
}

// A mark of a company is the one of its address, never of what only looks like it.
@Test func aMarkIsGivenOnlyToWhoseItIs() {
    #expect(brandOf("codex") == "openai")
    #expect(brandOf("claude") == "claude")
    #expect(brandOf("somebody") == nil)
    #expect(brandAt("https://api.openrouter.ai/v1") == "openrouter")
    #expect(brandAt("https://evilslack.com") == nil)
    #expect(brandAt("not an address") == nil)
}

@Test func theMonthOfTheAgendaIsWholeWeeksFromMonday() throws {
    let days = Days.month("2026-12-01", try calendar())

    #expect(days.first == "2026-11-30")
    #expect(days.last == "2027-01-03")
    #expect(days.count == 35)
}

@Test func theMonthsAheadAreCountedFromTheFirstDayOfThisOne() throws {
    let calendar = try calendar()
    let now = try #require(Days.date("2026-12-31", calendar))

    #expect(Days.firstOfMonth(now: now, calendar) == "2026-12-01")
    #expect(Days.firstOfMonth(months: 2, now: now, calendar) == "2027-02-01")
    #expect(Days.firstOfMonth(months: -12, now: now, calendar) == "2025-12-01")
}

// What the page of a bot does not show must go back as it came.
@Test func aProfileChangedKeepsWhatThePageDoesNotShow() {
    let profile = Value.object(["name": "Lia", "folder": "casa", "limitUsd": .number(10)])

    let changed = profile.setting("name", "Nina").setting("limitUsd", nil)

    #expect(changed == .object(["name": "Nina", "folder": "casa"]))
}

@Test func takingTheLastOneOutStopsABotFromAsking() {
    let others = ["a", "b"]
    let team = Value.object(["delegates": true])

    let one = calling(team, "a", on: false, others: others)
    #expect(one["calls"] == .list(["b"]))
    let none = calling(one, "b", on: false, others: others)
    #expect(none["delegates"] == false)
    #expect(none["calls"] == .list([]))
    // Everybody again is kept as nobody in particular.
    #expect(calling(one, "a", on: true, others: others)["calls"] == .list([]))
    #expect(called(team, others: others) == ["a", "b"])
}

@Test func theWayOfTalkingIsReadByItsLength() {
    #expect(talkOf("short") == "short")
    #expect(talkOf("complete") == "explained")
    #expect(talkOf("") == "warm")
}

@Test func theLimitGoesAwayBelowItsLastStep() {
    #expect(stepped(nil, by: 5) == 5)
    #expect(stepped(12, by: -5) == 7)
    #expect(stepped(5, by: -5) == nil)
}

@Test func aPauseUntilTomorrowEndsAtSevenInTheMorning() throws {
    let calendar = try calendar()
    let night = try #require(Days.moment("2026-12-31", "23:30", calendar))

    let until = tomorrowMorning(Date(timeIntervalSince1970: Double(night) / 1000), calendar)

    #expect(until == Days.moment("2027-01-01", "07:00", calendar))
}

// An owner is written without a role with a name, and a retired bot may leave its routines to nobody.
@Test func whatIsNotChosenIsNotSent() {
    #expect(Command.setRole("p", role: "member").fields["roleId"] == nil)
    #expect(Command.retire("lia", heir: nil).fields["heir"] == nil)
    #expect(Command.pause(["lia"], until: nil).fields["until"] == nil)
}

// A model of one program given to another would leave the bot unable to answer.
@Test func anotherRunnerBringsAModelOfItsOwn() {
    let models = Models(claude: ["sonnet"], codex: ["gpt"])
    let profile = Value.object(["engine": "claude", "model": "sonnet"])

    #expect(running(profile, by: "codex", models: models)["model"] == "gpt")
    #expect(running(profile, by: "@goose", models: models) == .object(["engine": "acp", "model": "@goose:"]))
    #expect(runnerOf(engine: "acp", model: "@goose:large") == "@goose")
    let choices = modelChoices(models, runner: "claude", model: "older", ownChoice: "Own")
    #expect(choices.map(\.value) == ["older", "sonnet"])
}

// A month of another year read without it would pass for one of this year.
@Test func aMonthOfAnotherYearSaysIt() throws {
    let calendar = try calendar()
    let now = try #require(Days.date("2027-01-10", calendar))
    let words = words(for: "pt-BR")

    let january = try #require(Days.date("2027-01-01", calendar))
    #expect(words.monthTitle(january, now: now, calendar: calendar) == "Janeiro")
    let december = try #require(Days.date("2026-12-01", calendar))
    #expect(words.monthTitle(december, now: now, calendar: calendar) == "Dezembro 2026")
}
