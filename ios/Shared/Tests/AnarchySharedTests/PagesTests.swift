// What the pages make of what was read and of what was written over it.
import Foundation
import Testing

@testable import AnarchyShared

private func calendar() throws -> Calendar {
    var found = Calendar(identifier: .gregorian)
    found.timeZone = try #require(TimeZone(identifier: "America/Sao_Paulo"))
    return found
}

private func written(_ commands: Command...) -> [Write] {
    commands.enumerated().map { at, one in
        var one = one
        one.written = "w\(at)"
        return Write(command: one)
    }
}

private let cards = [
    Item(id: "a", kind: "task", title: "Comprar pão", stage: "todo"),
    Item(id: "b", kind: "task", title: "Ligar para a Bia", stage: "todo"),
]

@Test func twoThingsMarkedBeforeTheServerAnswersAreBothMarked() throws {
    let after = cards.after(
        written(.finishItem("a", done: true), .finishItem("b", done: true)), bots: [], calendar: try calendar())

    #expect(after.map(\.stage) == ["done", "done"])
    #expect(after.allSatisfy { $0.doneAt != nil })
}

@Test func aCardGoesAheadOfAnotherAndANewOneIsPutLast() throws {
    let after = cards.after(
        written(
            .moveItem("b", to: "todo", before: "a"),
            .saveItem(["id": "c", "kind": "task", "title": "Regar", "version": .number(0), "agent": "Lia"])),
        bots: [Agent(id: "lia", name: "Lia")], calendar: try calendar())

    #expect(after.map(\.id) == ["b", "a", "c"])
    #expect(after.last?.stage == "todo")
    #expect(after.last?.agentId == "lia")
}

@Test func aWeekHasTheEventsOfTheCalendarsAndTheThingsWithADate() throws {
    let calendar = try calendar()
    let morning = try #require(Days.moment("2026-12-24", "09:00", calendar))
    let agenda = Agenda(
        items: [Item(id: "i", kind: "reminder", title: "Remédio", day: "2026-12-24")],
        events: [
            CalendarEvent(id: "e", calendarId: "two", title: "Dentista", startAt: morning, endAt: morning + 1),
            CalendarEvent(id: "h", calendarId: "one", title: "Feriado", day: "2026-12-25", until: "2026-12-25"),
        ])
    let calendars = [LinkedCalendar(id: "one"), LinkedCalendar(id: "two")]

    let found = entries(of: agenda, calendars: calendars, unshown: [], calendar: calendar)

    #expect(found.map(\.title) == ["Remédio", "Dentista", "Feriado"])
    #expect(found.map(\.tone) == [ourTone, "orange", "blue"])
    #expect(found.map(\.allDay) == [true, false, true])
    #expect(entries(of: agenda, calendars: calendars, unshown: [ourCalendar, "one"], calendar: calendar).count == 1)
}

@Test func whatABotAsksToMarkIsReadFromTheCommand() throws {
    let calendar = try calendar()

    let asked = try #require(
        Proposed("Add to the calendar Casa\nDentista\n2026-12-24 14:00 to 2026-12-24 15:00", calendar: calendar))
    let day = try #require(Proposed("Remove it\nFeriado\n2026-12-25 to 2026-12-25", calendar: calendar))

    #expect([asked.change, day.change] == [.add, .remove])
    #expect(asked.at == Days.moment("2026-12-24", "14:00", calendar))
    #expect(day.at == nil)
    #expect(Proposed("something else", calendar: calendar) == nil)
}

@Test func daysAreCountedInTheCalendarOfThePerson() throws {
    let calendar = try calendar()
    let friday = try #require(Days.date("2026-12-25", calendar))

    #expect(Days.monday(now: friday, calendar) == "2026-12-21")
    #expect(Days.monday(weeks: 1, now: friday, calendar) == "2026-12-28")
    #expect(Days.adding(7, to: "2026-12-28", calendar) == "2027-01-04")
}

@Test func whatWaitsOnTheDeviceOutlivesTheAppAndGoesOnce() async throws {
    let file = FileManager.default.temporaryDirectory.appendingPathComponent("\(newId()).db")
    defer { try? FileManager.default.removeItem(at: file) }
    try await Task { @TeamActor in
        let store = try SqliteStore(file: file)
        for var command in [Command.finishItem("a", done: true), Command.finishItem("b", done: true)] {
            command.written = newId()
            store.hold(command)
            store.hold(command)
        }
        store.keep("calendars", "[]")

        let again = try SqliteStore(file: file)
        let waiting = again.waiting()

        #expect(waiting.map { $0.fields["id"]?.string } == ["a", "b"])
        #expect(waiting.allSatisfy { $0.key != nil })
        #expect(again.kept("calendars") == "[]")
        again.release(waiting[0])
        #expect(again.waiting().count == 1)
    }.value
}
