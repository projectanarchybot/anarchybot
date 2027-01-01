// What the pages of lists, money and health say of the things.
import Foundation
import Testing

@testable import AnarchyShared

private func reader() -> RowReader {
    RowReader(words: words(for: "pt"), pages: pageWords(for: "pt"), today: "2027-01-01", mine: ["Marina"])
}

// It catches the things of another person told as one's own, and a habit counting last week.
@Test func aRowSaysWhoAddedItAndHowTheWeekGoes() {
    let entry = Item(id: "e", kind: "entry", title: "Leite", madeBy: "Théo")
    let habit = Item(
        id: "h", kind: "habit", title: "Caminhar",
        data: .object(["marks": .list(["2026-12-27", "2026-12-28", "2027-01-01"]), "per_week": .number(3)]))

    #expect(entry.row(reader()).sub == pageWords(for: "pt").things_added("Théo"))
    #expect(habit.row(reader()).done == 2)
    #expect(habit.row(reader()).of == 3)
}

// It catches the chart of a week drawn from another measure, or a flat week dividing by nothing.
@Test func aWeekIsOfTheLatestMeasure() throws {
    let read = { (day: String, measure: String, value: Int64) in
        Item(
            id: day + measure, kind: "health", data: .object(["measure": .text(measure), "value": .number(value)]),
            day: day)
    }
    let health = [read("2026-12-30", "Peso", 72), read("2026-12-31", "Pressão", 12), read("2027-01-01", "Peso", 72)]

    let week = try #require(weekOf(health, today: "2027-01-01"))

    let measured = week.days.compactMap { $0.reading }
    #expect(measured.count == 2)
    #expect(week.height(of: week.last) == 0)
    #expect(written(71.5) == "71.5" && written(72) == "72")
}

// It catches "Mercado" and "mercado" shown as two lists, or the list itself counted as something to get.
@Test func aListIsCountedOnceAndByWhatWaits() {
    let counts = [
        KindCount(kind: "list", list: "Mercado", open: 1, everybody: true),
        KindCount(kind: "entry", list: "mercado", open: 3),
        KindCount(kind: "parcel", open: 2),
    ]

    let lists = ownLists(counts)
    let open = lists.map { $0.open }
    #expect(open == [3])
    #expect(lists.first?.everybody == true)
}

// It catches one line typed with several things saved as one, or the amount left in the name.
@Test func whatIsTypedIsSplitIntoThingsAndAmounts() {
    #expect(splitMany("café, 2 kg de arroz e pão", language: "pt") == ["café", "2 kg de arroz", "pão"])
    #expect(quantityOf("2 kg de arroz").title == "Arroz")
    #expect(quantityOf("2 kg de arroz").quantity == "2 kg")
    #expect(quantityOf("pão").title == "Pão")
    #expect(quantityOf("pão").quantity == nil)
}

// It catches a sentence forgotten or corrected that stays on screen as it was until the server answers.
@Test func whatWasWrittenOfASentenceShowsAtOnce() {
    let facts = [Fact(id: "a", text: "Mora em Recife"), Fact(id: "b", text: "Corre cedo")]
    let writes = [Command.removeMemoryNote("a"), .pinFact("b", true)].map { Write(command: $0) }

    let kept = facts.after(writes, archived: false)
    let (ids, archived) = (kept.map { $0.id }, facts.after(writes, archived: true).map { $0.id })
    #expect(ids == ["b"])
    #expect(kept.first?.pinned == true)
    #expect(archived == ["a", "b"])
}
