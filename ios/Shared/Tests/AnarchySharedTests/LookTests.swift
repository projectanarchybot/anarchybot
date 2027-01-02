import Foundation
import Testing

@testable import AnarchyShared

@Test func everyDrawingOfTheWebCanBeRead() {
    let drawn =
        Icons.all.flatMap { [$0.parts, $0.body, $0.piece, $0.mark, $0.sign ?? ""] }
        + botBodies.values + botEyes.values.map(\.path)

    #expect(drawn.filter({ strokes(of: $0) == nil }) == [])
}

@Test func anArcIsDrawnAsCurvesThatEndWhereItEnds() throws {
    let found = try #require(strokes(of: "M0 0a5 5 0 0110 0z"))

    #expect(found.first == .move(Point(0, 0)))
    #expect(found.last == .close)
    guard case .curve(_, _, let end) = found[found.count - 2] else {
        Issue.record("not a curve: \(found)")
        return
    }
    #expect(end == Point(10, 0))
}

@Test func markdownIsCutIntoBlocks() {
    let text = "# Título\nUma linha\noutra\n\n- um\n2) dois\n> disse\n```\nlet a\n"

    #expect(
        blocks(of: text) == [
            .heading("Título"), .paragraph("Uma linha\noutra"), .item(mark: "•", text: "um"),
            .item(mark: "2)", text: "dois"), .quote("disse"), .code("let a\n"),
        ])
}

@Test func theWordsAreThoseOfTheWeb() {
    let pt = words(for: "pt-BR")

    #expect(pt.yesterday == "ontem")
    #expect(words(for: "en").yesterday == "yesterday")
    #expect([pt.stepsDone(1), pt.stepsDone(3)] == ["1 passo", "3 passos"])
    #expect(pt.doing(Doing(kind: "read", target: "a.txt")) == "Lendo a.txt")
    #expect(took(125_000, locale: Locale(identifier: "en")) == "2 min 5 s")
    #expect(took(1_500, locale: Locale(identifier: "en")) == "1.5 s")
}

@Test func whatComesTodayIsSaidByItsTimeAndElseWithItsDay() throws {
    var calendar = Calendar(identifier: .gregorian)
    calendar.timeZone = try #require(TimeZone(identifier: "UTC"))
    let locale = Locale(identifier: "pt_BR")
    let now = Date(timeIntervalSince1970: 1_800_000_000)
    let at = { (date: Date) in
        words(for: "pt").comingIn(
            Int64(date.timeIntervalSince1970 * 1000), locale: locale, now: now, calendar: calendar)
    }

    let today = at(now)
    let later = at(now.addingTimeInterval(86_400))

    #expect(today.contains(":") && !today.contains(" "))
    #expect(later.hasPrefix("em ") && later.hasSuffix(", \(today)"))
}

@Test func aDayIsSaidByItsNameWhileItIsNear() throws {
    var calendar = Calendar(identifier: .gregorian)
    calendar.timeZone = try #require(TimeZone(identifier: "UTC"))
    let pt = words(for: "pt-BR")
    let friday = try #require(Days.date("2026-12-25", calendar))
    let said = { (day: String) in pt.dayFor(day, now: friday, calendar: calendar) }

    #expect([said("2026-12-25"), said("2026-12-26"), said("2026-12-28")] == ["Hoje", "Amanhã", "Segunda"])
    #expect(said("2027-01-20").contains("20"))
    #expect(pt.dayHeading("2026-12-29", now: friday, calendar: calendar) == "Terça, 29")
    #expect([stopwatch(134_000), stopwatch(3_734_000)] == ["2:14", "1:02:14"])
}

/// The store is found by it: the system says "pt-BR", and what is packed is named "pt".
@Test func whatThePhoneSpeaksIsOneOfTheLanguagesOfTheApp() {
    #expect(["pt-BR", "pt-PT", "pt", "en-US", "fr"].map(tongue(of:)) == ["pt", "pt", "pt", "en", "en"])
}
