// What each widget shows: with no bot, before the choice, of another server or person, and with what was
// pressed and has not got there yet. The same cases as on Android (GlanceTest.kt).
import Foundation
import Testing

@testable import AnarchyShared

private let server = "https://casa.exemplo.com"
private let person = "owner"
private let dayMs: Int64 = 24 * 60 * 60 * 1000

private let utc: Calendar = {
    var calendar = Calendar(identifier: .gregorian)
    calendar.timeZone = TimeZone(secondsFromGMT: 0) ?? .current
    return calendar
}()

/// Wednesday, 23 December 2026, 09:40.
private let now = Days.moment("2026-12-23", "09:40", utc) ?? 0

private let choiceOfNina = Picked(server: server, person: person, bot: "nina")
private let withMoney = Picked(server: server, person: person, money: true)

private func team(_ bots: [String] = ["nina"], talks: [ConversationSummary] = []) -> TeamState {
    var state = TeamState()
    state.workspace = Workspace(
        me: Me(id: person), agents: bots.map { Agent(id: $0, name: $0.capitalized) }, conversations: talks)
    return state
}

private func item(_ id: String, _ kind: String, _ title: String, data: Value = .absent, day: String? = "2026-12-23")
    -> Item
{
    Item(id: id, kind: kind, title: title, data: data, day: day, version: 1)
}

private func read(
    _ items: [Item] = [], at: Int64 = now, spent: Spent? = nil, week: [WeekNumber]? = nil,
    routines: [Routine]? = nil, heard: [Piece] = []
) -> Fetched {
    Fetched(
        server: server, person: person, items: Dictionary(grouping: items, by: \.kind), at: at, spent: spent,
        week: week, routines: routines, heard: heard)
}

private func input(
    _ team: TeamState? = team(), choice: Picked? = choiceOfNina, items: [Item] = [], pressed: [Act] = [],
    words: any Words = PtWords(), at place: String = server, fetched: Fetched? = nil, now moment: Int64 = now
) -> Input {
    Input(
        words: words, team: team, choice: choice, server: place, fetched: fetched ?? read(items),
        pending: pressed.map { Pending(server: server, person: person, act: $0, made: now) }, now: moment,
        calendar: utc)
}

private struct Other: Error { let shown: Glimpse }

/// What a touch would do, for the one that has to be a deed.
private func deed(_ tap: Tap?) throws -> Act {
    guard case .act(let act)? = tap else { throw Untouchable(tap: tap) }
    return act
}

private struct Untouchable: Error { let tap: Tap? }

private func note(_ widget: Glance, _ input: Input) throws -> Glimpse.Note {
    let shown = glimpse(of: widget, input)
    guard case .note(let note) = shown else { throw Other(shown: shown) }
    return note
}

private func doseShown(_ input: Input) throws -> Glimpse.Medicine {
    let shown = glimpse(of: .medicine, input)
    guard case .medicine(let medicine) = shown else { throw Other(shown: shown) }
    return medicine
}

private func bill(_ input: Input) throws -> Glimpse.Bill {
    let shown = glimpse(of: .bill, input)
    guard case .bill(let bill) = shown else { throw Other(shown: shown) }
    return bill
}

private func money(_ input: Input) throws -> Glimpse.Money {
    let shown = glimpse(of: .money, input)
    guard case .money(let money) = shown else { throw Other(shown: shown) }
    return money
}

private func dinner(_ input: Input) throws -> Glimpse.Dinner {
    let shown = glimpse(of: .menu, input)
    guard case .dinner(let dinner) = shown else { throw Other(shown: shown) }
    return dinner
}

private func shoppingShown(_ input: Input) throws -> Glimpse.Shopping {
    let shown = glimpse(of: .shopping, input)
    guard case .shopping(let list) = shown else { throw Other(shown: shown) }
    return list
}

private func botShown(_ input: Input) throws -> Glimpse.One {
    let shown = glimpse(of: .bot, input)
    guard case .one(let one) = shown else { throw Other(shown: shown) }
    return one
}

private func asking(_ input: Input) throws -> Glimpse.Ask {
    let shown = glimpse(of: .ask, input)
    guard case .ask(let ask) = shown else { throw Other(shown: shown) }
    return ask
}

private func waitingShown(_ input: Input) throws -> Glimpse.Said {
    let shown = glimpse(of: .waiting, input)
    guard case .said(let said) = shown else { throw Other(shown: shown) }
    return said
}

private func week(_ input: Input) throws -> Glimpse.Week {
    let shown = glimpse(of: .week, input)
    guard case .week(let week) = shown else { throw Other(shown: shown) }
    return week
}

private func said(_ input: Input) throws -> Glimpse.Said {
    let shown = glimpse(of: .morning, input)
    guard case .said(let said) = shown else { throw Other(shown: shown) }
    return said
}

private func tasksShown(_ input: Input) throws -> Glimpse.Tasks {
    let shown = glimpse(of: .tasks, input)
    guard case .tasks(let tasks) = shown else { throw Other(shown: shown) }
    return tasks
}

private func routine(agent: String = "nina", at: String = "07:00", ran: Int64? = now - 2 * 60 * 60 * 1000) -> Routine {
    Routine(
        id: "r", name: "Bom dia", agentId: agent, on: true, when: When(kind: "clock", at: at),
        runs: ran.map { [Run(at: $0, status: "done", conversationId: "c")] } ?? [])
}

private let pt = PtWords()

@Test func withNoBotEveryWidgetThatNeedsOneAsksForTheFirst() throws {
    for widget in Glance.allCases where widget.needsBot {
        let shown = try note(widget, input(team([]), choice: nil))
        #expect(shown.title == pt.app_noBotsTitle)
        #expect(shown.tap == .open("#/novo-bot"))
    }
}

@Test func noBotIsEverChosenForThePerson() throws {
    for widget in Glance.allCases where widget.asks {
        #expect(try note(widget, input(choice: nil)).tap == .choose)
    }
}

@Test func theChoiceMadeInAnotherServerOrByAnotherPersonSaysNothing() throws {
    let elsewhere = Picked(server: "https://outra.exemplo.com", person: person, bot: "nina")
    for other in [elsewhere, Picked(server: server, person: "someone", bot: "nina")] {
        #expect(try note(.bot, input(choice: other)).tap == .choose)
    }
}

@Test func whatWasReadOfAnotherServerIsNotShown() throws {
    let task = item("t", "task", "Ligar para o banco")
    #expect(try tasksShown(input(items: [task], at: "https://outra.exemplo.com")).tasks.isEmpty)
}

@Test func leavingShowsNothingOfTheServer() throws {
    for widget in Glance.allCases {
        #expect(try note(widget, input(nil)).note == pt.app_enterNote)
    }
}

@Test func aDoseTakenShowsAtOnce() throws {
    let times = Value.object(["times": .list(["08:00", "22:00"])])
    let vitamin = item("m", "medicine", "Vitamina D", data: times, day: nil)
    let before = try doseShown(input(items: [vitamin]))
    #expect(before.time == "Agora, 8:00")
    let act = try deed(before.take?.tap)
    #expect(act.at == "08:00")
    #expect(try doseShown(input(items: [vitamin], pressed: [act])).time == "Hoje, 22:00")
}

@Test func aBillPutOffOrPaidLeavesAndItsValueIsHiddenUnlessAsked() throws {
    let amount = Value.object(["amount": .object(["cents": .number(14890), "currency": "BRL"])])
    let light = item("b", "bill", "Conta de luz", data: amount)
    let hidden = Picked(server: server, person: person)
    #expect(try bill(input(choice: hidden, items: [light])).amount == "—")
    #expect(try bill(input(choice: withMoney, items: [light])).amount.contains("148,90"))
    for deed in [Deed.later, .done] {
        let pressed = [Act(deed: deed, target: "b", kind: "bill", version: 1)]
        _ = try note(.bill, input(choice: hidden, items: [light], pressed: pressed))
    }
}

@Test func whatTheMenuLacksIsPutOnTheListOnce() throws {
    let potatoes = Value.object(["ingredients": .list(["batata"])])
    let chicken = item("d", "meal", "Frango assado", data: potatoes)
    let act = try deed(try dinner(input(items: [chicken])).add?.tap)
    #expect(try dinner(input(items: [chicken], pressed: [act])).add == nil)
    let list = try shoppingShown(input(items: [chicken], pressed: [act, act]))
    #expect(list.rows.map(\.title) == ["Batata"], "pressed twice, it is there once")
    #expect(list.rows.first?.tap == nil, "one on its way has nothing to mark")
}

@Test func aTaskMarkedShowsAtOnceAndOldNewsSaysSinceWhen() throws {
    let task = item("t", "task", "Ligar para o banco")
    let act = Act(deed: .done, target: "t", kind: "task", version: 1)
    let shown = try tasksShown(input(items: [task], pressed: [act], words: EnWords()))
    #expect(shown.tasks.map(\.done) == [true])
    #expect(shown.count == "1 of 1")
    #expect(shown.since == nil)
    #expect(try tasksShown(input(choice: nil, words: EnWords(), fetched: read(at: 1))).since != nil)
}

@Test func theMonthSaysItsTotalAndItsCeilingOnlyWhenThereIsOne() throws {
    func shown(_ total: Int64, _ ceiling: Int64? = nil, choice: Picked = withMoney, month: String = "2026-12")
        throws -> Glimpse.Money
    {
        let spent = Spent(currency: "BRL", total: total, ceiling: ceiling, month: month)
        return try money(input(choice: choice, fetched: read(spent: spent)))
    }
    let none = try shown(124_000)
    #expect(none.amount.contains("1.240"))
    #expect(none.note.isEmpty)
    #expect(none.part == nil)
    let under = try shown(124_000, 200_000)
    #expect(under.note.hasPrefix("de "))
    #expect(under.part == 0.62)
    #expect(!under.over)
    let over = try shown(250_000, 200_000)
    #expect(over.note.hasPrefix("Passou de "))
    #expect(over.part == 1)
    #expect(over.over)
    #expect(try shown(0).amount.contains("0"))
    let hidden = try shown(250_000, 200_000, choice: Picked(server: server, person: person))
    #expect(hidden.amount == "—")
    #expect(hidden.note.isEmpty)
    #expect(hidden.part == nil)
    #expect(try shown(5, month: "2026-11").amount == "—")
}

@Test func theWeekShowsUpToThreeNumbersAndAsksForThemWithNone() throws {
    func numbers(_ numbers: [WeekNumber]) -> Input { input(choice: withMoney, fetched: read(week: numbers)) }
    let training = WeekNumber(label: "Treinos", done: 2, of: 3)
    let nights = WeekNumber(label: "Noites com 7 horas", of: 6)
    let outside = WeekNumber(label: "Gasto fora de casa", done: 12_000, of: 25_000, currency: "BRL")
    #expect(try week(numbers([training])).numbers.count == 1)
    #expect(try week(numbers([training, nights])).numbers.count == 2)
    let three = try week(numbers([training, nights, outside]))
    #expect(three.numbers.map(\.value).first == "2 de 3")
    #expect(three.numbers[1].value == pt.offering_uncounted)
    #expect(three.numbers[1].part == 0)
    #expect(three.numbers[2].value.contains("250"))
    #expect(three.line == "Faltam 4 dias")
    #expect(try note(.week, numbers([])).tap == .open("#/nova/nina/semana"))
    let hidden = input(choice: Picked(server: server, person: person), fetched: read(week: [outside]))
    #expect(try week(hidden).numbers.map(\.value) == ["—"])
}

@Test func theWeekOfBeforeIsNotShownAsThisOne() throws {
    let before = read(at: now - 7 * dayMs, week: [WeekNumber(label: "Treinos", done: 3, of: 3)])
    _ = try note(.week, input(choice: withMoney, fetched: before))
}

@Test func theMorningIsWhatItsRoutineWroteToday() throws {
    func told(_ latest: String) -> TeamState { team(talks: [ConversationSummary(id: "c", latest: latest)]) }
    let heard = [Piece(id: "m1", title: "Bom dia", agentId: "nina")]
    let morning = try said(
        input(told("Nina: 3 compromissos e 1 conta."), fetched: read(routines: [routine()], heard: heard)))
    #expect(morning.title == "Bom dia")
    #expect(morning.line == "3 compromissos e 1 conta.")
    #expect(morning.keys.map(\.tap) == [.hear("m1"), .open("#/")])
    // What the person answered since is not the summary.
    let answered = try said(input(told("Obrigado"), fetched: read(routines: [routine()])))
    #expect(answered.line == "Bom dia")
    #expect(answered.keys.map(\.tap) == [.open("#/")])
}

@Test func theSummaryOfYesterdayIsNotShownAsOfToday() throws {
    for ran in [now - dayMs, nil] {
        let shown = try note(.morning, input(fetched: read(routines: [routine(ran: ran)])))
        #expect(shown.title == pt.app_noSummaryToday)
    }
    // Just past midnight, what ran a moment ago was yesterday.
    let midnight = Days.moment("2026-12-23", "00:00", utc) ?? 0
    let late = read(routines: [routine(at: "00:00", ran: midnight - 1)])
    #expect(try note(.morning, input(fetched: late, now: midnight)).title == pt.app_noSummaryToday)
}

@Test func withNoRoutineOfTheMorningOrItsBotGoneOneIsOffered() throws {
    for routines in [[], [routine(at: "18:00")], [routine(agent: "gone")]] {
        let shown = try note(.morning, input(fetched: read(routines: routines)))
        #expect(shown.tap == .open("#/rotinas"))
    }
}

@Test func aWidgetWhoseBotWasRemovedAsksToChooseAgain() throws {
    for widget in [Glance.ask, .bot, .day] {
        let choice = Picked(server: server, person: person, bot: "gone")
        #expect(try note(widget, input(choice: choice)).tap == .choose)
    }
}

@Test func aBotOpensTheTalkThatMovedLast() throws {
    let talks = [
        ConversationSummary(id: "new", agentIds: ["nina"], latest: "Até já", updatedAt: now),
        ConversationSummary(id: "old", agentIds: ["nina"], latest: "Zero novidades", updatedAt: now - dayMs),
    ]
    #expect(try botShown(input(team(talks: talks))).open == .open("#/conversa/new"))
}

@Test func talkingFromAWidgetOpensListening() throws {
    let ask = try asking(input())
    #expect(ask.talk == .open("#/nova/nina/falar"))
    #expect(ask.open == .open("#/nova/nina"))
    #expect(ask.shortcuts.count == 4)
    // The call is no address: only the button of the widget makes it.
    #expect(ask.shortcuts.last?.tap == .call("nina"))
}

@Test func theLockScreenSaysWhoWaitsAndNothingOfWhatIsAsked() throws {
    var state = team()
    let approval = Approval(id: "a", kind: "press", target: "Resposta para a escola")
    state.workspace?.requests = [Request(conversationId: "c", messageId: "m", agentId: "nina", approval: approval)]
    let choice = Picked(server: server, person: person, bot: allBots)
    #expect(try waitingShown(input(state, choice: choice)).locked == ["Nina espera você"])
    let unread = Picked(server: server, person: person, bot: allBots, text: false)
    let hidden = try waitingShown(input(state, choice: unread))
    #expect(hidden.line == pt.app_unlockToRead)
    #expect(hidden.keys.map(\.label) == [pt.app_readIt], "nothing is said yes to without being read")
}

@Test func theListOfTheSystemShowsNothingOfAnybody() throws {
    for widget in Glance.allCases {
        guard case .note(let note) = preview(of: widget, PtWords()) else { throw Other(shown: .note(.empty)) }
        #expect(note.title == PtWords().name(of: widget) && note.note == PtWords().about(widget))
    }
}
