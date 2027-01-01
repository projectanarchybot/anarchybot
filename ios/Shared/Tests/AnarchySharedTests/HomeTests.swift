// What the first screen and the sentence of an automation say of what only the server knows.
import Foundation
import Testing

@testable import AnarchyShared

private let aDay: Int64 = 86_400_000

// It catches the question about the routines lost on the way, or "in 2 days" said as 3 for a few hours more.
@Test func theDaysLeftBeforeTheRoutinesPauseAreRounded() throws {
    let home = try JSONDecoder().decode(
        Home.self, from: Data(#"{"away":{"days":5,"routines":3,"pausesAt":1000}}"#.utf8))
    let away = try #require(home.away)

    #expect(away.days == 5 && away.routines == 3)
    #expect(away.daysLeft(at: 1000 - 2 * aDay - aDay / 3) == 2)
    #expect(away.daysLeft(at: 1000 - 2 * aDay - aDay * 2 / 3) == 3)
}

// It catches a meal of the menu, something done or of another day told as due today.
@Test func onlyWhatIsStillToDoTodayIsDue() {
    let day = "2027-01-01"
    let things = [
        Item(id: "bill", kind: "bill", day: day), Item(id: "meal", kind: "meal", day: day),
        Item(id: "done", kind: "reminder", day: day, doneAt: 1), Item(id: "later", kind: "reminder", day: "2027-01-02"),
    ]

    let due = things.dueToday(day).map { $0.id }

    #expect(due == ["bill"])
}

// It catches a Pix code offered as a bar code, and the amount, place or first line of a thing left unsaid.
@Test func aThingDueSaysWhatItCostsAndHowItsCodeIsCalled() {
    let (words, pages) = (words(for: "pt"), pageWords(for: "pt"))
    let bill = Item(
        id: "b", kind: "bill", title: "Luz", text: "Vence hoje\nsegunda linha",
        data: .object([
            "where": "Casa", "pay_code": "000201abc",
            "amount": .object(["cents": .number(1250), "currency": "BRL"]),
        ]))
    var other = bill
    other.data = .object(["pay_code": "34191"])

    #expect(bill.dueNote(words) == "\(words.price(Amount(cents: 1250, currency: "BRL"))). Casa. Vence hoje")
    #expect(bill.payLabel(words) == words.homePage_copyPix)
    #expect(other.payLabel(words) == words.homePage_copyCode)
    #expect(Item(id: "n", kind: "bill").payLabel(words) == nil)
    #expect(pages.things_fromNotice.isEmpty == false)
}

// It catches the bars of a run lighting a way it did not go, or one stopped shown as still going.
@Test func theBarsOfARunLightWhereItGot() {
    let step = { (state: String) in RunStep(state: state) }
    var run = FlowRun(id: "r", state: "running", steps: [step("done"), step("notTaken"), step("doing"), step("next")])

    #expect(run.lit == [true, false, true, false])
    run.state = "failed"
    #expect(run.lit == [true, false, false, false])
}

// It catches a notice of the phone, which Android can choose, being told as an event nobody knows.
@Test func everyEventAndFieldHasItsWords() {
    let pages = pageWords(for: "pt")

    for (event, fields) in eventFields {
        #expect(eventSaid(pages, event).word != pages.automations_unknown(event))
        for field in fields where field != "before" {
            #expect(fieldSaid(pages, field).name != pages.automations_fields_before_name)
        }
    }
    #expect(eventFields.contains { $0.event == "notice_arrived" && $0.fields == ["app", "words"] })
}
