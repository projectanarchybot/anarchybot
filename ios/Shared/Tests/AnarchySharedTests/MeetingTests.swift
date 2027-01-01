// What the server tells of meetings and of calls that ended, and what the screens make of it.
import Foundation
import Testing

@testable import AnarchyShared

private let planned = """
    {"id":"m","conversationId":"c","title":"Semana","chair":"a","state":"planned","byVoice":false,"toBoard":true,
    "every":"week","weekday":2,"at":"09:00","turnLimit":15,"turns":0,"asking":false,
    "bots":[{"agentId":"a","ready":true,"missed":false},{"agentId":"b","ready":false,"missed":true,"task":"Café"}],
    "topics":[{"id":1,"title":"Estoque","minutes":3,"state":"done","recap":false},
    {"id":2,"title":"Compras","agentId":"b","minutes":5,"state":"now","recap":false},
    {"id":3,"title":"Fim","minutes":2,"state":"next","recap":false}],
    "points":[],"hands":["b"],"shown":[{"kind":"chart","title":"Vendas","points":[["seg",3],["ter",4.5]]}],
    "previous":false,"requests":9}
    """

private func meeting(_ json: String = planned) throws -> Meeting {
    try JSONDecoder().decode(Meeting.self, from: Data(json.utf8))
}

private func ended(_ id: String, _ from: Int64, _ to: Int64) -> Meeting {
    var one = Meeting(id: id, conversationId: "c", chair: "a", state: "ended")
    one.startedAt = from
    one.endedAt = to
    return one
}

private func said(_ id: String, _ at: Int64) -> Message { Message(id: id, at: at, text: id) }

private func rowIds(_ rows: [ThreadRow]) -> [String] { rows.map(\.id) }

@Test func aMeetingIsReadWithWhatIsShownInIt() throws {
    let read = try meeting()

    #expect(read.bots.map(\.missed) == [false, true])
    #expect(read.topics.map(\.state) == ["done", "now", "next"])
    #expect(read.shown.first?.rows(of: "chart") == [["seg", "3"], ["ter", "4.5"]])
    #expect(read.turnLimit == 15)
}

@Test func theServerTellsTheCallsAndTheMeetingsOfAConversation() throws {
    let calls = decodeFrame(
        Data(
            #"{"type":"calls","conversationId":"c","seq":1,"calls":[{"id":"k","agentId":"a","startedAt":5}]}"#.utf8))
    let meetings = decodeFrame(Data(#"{"type":"meetings","conversationId":"c","meetings":[\#(planned)]}"#.utf8))
    var conversation = Conversation(id: "c")
    guard case .change(_, _, let one) = calls, case .change(_, _, let two) = meetings else {
        Issue.record("not read")
        return
    }

    conversation = try #require(conversation.after(one)?.after(two))

    #expect(conversation.calls.map(\.startedAt) == [5])
    #expect(conversation.meetings.map(\.id) == ["m"])
}

@Test func theEventsOfAMeetingAreNamedInTheServer() {
    #expect(eventsRead.contains("calls"))
    #expect(eventsRead.contains("meetings"))
    #expect(meetingCommandsSent.allSatisfy { commandsSent.contains($0) })
    #expect(commandsSent.contains("answerArrival"))
}

@Test func theCommandsOfAMeetingSayWhatTheServerTakes() {
    let edit = MeetingEdit(
        bots: ["a"], topics: [TopicEdit(id: nil, title: "Feira", agentId: nil, minutes: 3)], toBoard: false,
        every: "once", weekday: 1, at: "", turnLimit: nil)

    #expect(
        Command.meetingSave("m", edit).frame(1)
            == #"{"edit":{"at":"","bots":["a"],"every":"once","toBoard":false,"#
            + #""topics":[{"minutes":3,"title":"Feira"}],"weekday":1},"id":"m","request":1,"type":"meetingSave"}"#)
    #expect(
        Command.meetingKeep("m", point: "p", kept: true).frame(2)
            == #"{"id":"m","kept":true,"point":"p","request":2,"type":"meetingKeep"}"#)
    #expect(
        Command.answerArrival("x", yes: false).frame(3)
            == #"{"id":"x","request":3,"type":"answerArrival","yes":false}"#)
}

@Test func theEditOfAMeetingKeepsItsLines() throws {
    let edit = try meeting().edit

    #expect(edit.bots == ["a", "b"])
    #expect(edit.topics.map(\.id) == [1, 2, 3])
    #expect(edit.turnLimit == 15)
    #expect(edit.toBoard)
}

@Test func aLineOfTheAgendaMovesUpAndDown() {
    #expect(["a", "b", "c"].moved(0, to: 2) == ["b", "c", "a"])
    #expect(["a", "b", "c"].moved(2, to: 1) == ["a", "c", "b"])
}

@Test func whereAMeetingStandsIsItsTopicAndElseItsTitle() throws {
    let words = words(for: "pt")
    var read = try meeting()

    #expect(words.place(of: read) == words.meetings_place("Compras", 2, 3))
    #expect(read.minutesLeft == 7)
    read.topics = []
    #expect(words.place(of: read) == "Semana")
}

@Test func aDayDueIsSaidByItsNameWhileItIsNear() throws {
    var calendar = Calendar(identifier: .gregorian)
    calendar.timeZone = try #require(TimeZone(identifier: "America/Sao_Paulo"))
    let now = try #require(calendar.date(from: DateComponents(year: 2027, month: 1, day: 4, hour: 12)))
    let words = words(for: "pt")

    #expect(words.dueDay("2027-01-04", now: now, calendar: calendar) == words.today)
    #expect(words.dueDay("2027-01-05", now: now, calendar: calendar) == words.tomorrow)
    #expect(words.dueDay("2027-01-03", now: now, calendar: calendar) == words.yesterday)
    #expect(words.dueDay("2027-01-08", now: now, calendar: calendar) == "sexta-feira")
    #expect(words.dueDay("2027-02-20", now: now, calendar: calendar).contains("20"))
    #expect(words.dueDay("soon", now: now, calendar: calendar) == "soon")
}

@Test func theCardsStandWhereTheyBeganAndFoldWhatWasSaidInThem() {
    var conversation = Conversation(id: "c")
    conversation.calls = [CallRecord(id: "k", agentId: "a", startedAt: 20, endedAt: 30)]
    conversation.meetings = [ended("m", 50, 60), Meeting(id: "n", conversationId: "c", chair: "a", state: "going")]
    let messages = [said("1", 10), said("2", 25), said("3", 40), said("4", 55), said("5", 70)]

    #expect(rowIds(conversation.thread(messages, open: [])) == ["1", "card-k", "3", "card-m", "5"])
    #expect(rowIds(conversation.thread(messages, open: ["k"])) == ["1", "card-k", "2", "3", "card-m", "5"])
}

@Test func aCardOlderThanWhatWasLoadedWaitsForIt() {
    var conversation = Conversation(id: "c")
    conversation.calls = [CallRecord(id: "k", agentId: "a", startedAt: 1, endedAt: 2)]
    conversation.hasOlder = true

    #expect(rowIds(conversation.thread([said("1", 10)], open: [])) == ["1"])
    conversation.hasOlder = false
    #expect(rowIds(conversation.thread([said("1", 10)], open: [])) == ["card-k", "1"])
}

@Test func theMeetingOfTheCallIsKeptAfterItEnds() {
    var conversation = Conversation(id: "c")
    conversation.meetings = [Meeting(id: "p", conversationId: "c", chair: "a", state: "planned")]
    #expect(conversation.sitting(nil) == "p")

    conversation.meetings = [Meeting(id: "g", conversationId: "c", chair: "a", state: "going")]
    #expect(conversation.sitting("p") == "g")

    conversation.meetings = [ended("g", 1, 2), Meeting(id: "q", conversationId: "c", chair: "a", state: "planned")]
    #expect(conversation.sitting("g") == "g")
}

@Test func theServerTellsWhoWaitsAtTheDoor() throws {
    let anywhere = try JSONDecoder().decode(
        Anywhere.self,
        from: Data(#"{"arrivals":[{"id":"x","device":"anarchy-ios · iPhone","near":"Campinas","at":1}]}"#.utf8))
    let pages = pageWords(for: "pt")
    let one = try #require(anywhere.arrivals.first)

    #expect(pages.deviceKind(one) == "iPhone")
    #expect(pages.deviceKind(Arrival(id: "y", device: "Chrome · Banana")) == pages.arrival_otherDevice)
    #expect(try JSONDecoder().decode(Anywhere.self, from: Data("{}".utf8)).arrivals.isEmpty)
}

@Test func theCameraSendsOnceASecondAndOnlyWhatChanged() {
    var showing = Showing()
    let still = [UInt8](repeating: 100, count: 64)
    var other = still
    for at in 0..<4 { other[at] = 200 }

    // `#expect` holds what it asks as a constant, and each of these moves `showing` on.
    let looked = [0, 500, 1_000].map { showing.looks(at: $0) }
    #expect(looked == [true, false, true])

    // Less than the noise of a camera is no change.
    var noise = still
    for at in 0..<3 { noise[at] = 200 }
    let sent = [still, still, noise, other].map { showing.sends($0) }
    #expect(sent == [true, false, false, true])

    showing.forget()
    let again = showing.sends(other)
    #expect(again)
}

@Test func aPictureIsMadeSmallerUntilTheServerTakesIt() {
    var tried: [Int] = []
    let picture = fitting(most: 100) { quality -> Data? in
        tried.append(quality)
        return Data(count: quality > 50 ? 101 : 80)
    }

    #expect(picture?.count == 80)
    #expect(tried == [80, 65, 50])
    #expect(fitting(most: 10) { _ in Data(count: 11) } == nil)
}
