// What the page of e-mail tells apart without any bot, and what changed between two texts of a reply.
import Foundation
import Testing

@testable import AnarchyShared

private func head(_ id: String, _ name: String, _ subject: String, newsletter: Bool = false) -> MailHead {
    MailHead(
        id: id, accountId: "a", from: MailContact(name: name, address: "\(id)@exemplo.com"), subject: subject,
        newsletter: newsletter, unsubscribe: newsletter)
}

@Test func whatWaitsForAYesComesApartFromWhatArrivedAndFromTheNewsletters() {
    let inbox = [
        head("1", "Marina", "Domingo"), head("2", "Paulo", "Contas"), head("3", "Loja", "Promo", newsletter: true),
    ]
    let drafts = [MailDraft(id: "d", accountId: "a", answers: "1")]
    let awaited = [
        MailAwaited(accountId: "a", messageId: "x", subject: "Orçamento"),
        MailAwaited(accountId: "a", messageId: "y", subject: "Convite"),
    ]
    let chased = MailDraft(id: "c", accountId: "a", inReplyTo: "y")

    let found = groupMail(inbox, drafts + [chased], awaited)

    #expect(found.ready.map(\.draft.id) == ["d", "c"])
    #expect(found.ready.first?.answered?.id == "1")
    #expect(found.arrived.map(\.id) == ["2"])
    #expect(found.newsletters.map(\.id) == ["3"])
    #expect(found.waiting.map(\.messageId) == ["x"])
}

@Test func whileSomethingIsLookedForNothingStaysFolded() {
    let inbox = [head("1", "Loja", "Promo do mês", newsletter: true), head("2", "Marina", "Domingo")]

    let found = groupMail(inbox, [], [], search: "  PROMO ")

    #expect(found.arrived.map(\.id) == ["1"])
    #expect(found.newsletters.isEmpty)
    #expect(groupMail(inbox, [], [], account: "outra").arrived.isEmpty)
}

@Test func aNameAndAnAddressAreReadOutOfWhatWasWritten() {
    #expect(addressOf("Marina Souza <marina@exemplo.com>") == "marina@exemplo.com")
    #expect(nameOf("Marina Souza <marina@exemplo.com>") == "Marina Souza")
    #expect(nameOf("<paulo@exemplo.com>") == "paulo@exemplo.com")
    #expect(addressOf("  paulo@exemplo.com ") == "paulo@exemplo.com")
}

@Test func onlyTheLinesThatChangedAreMarked() {
    let lines = difference("Oi, Paulo!\nVou sim.\nAbraço", "Oi, Paulo!\nChego ao meio-dia.\nAbraço")

    #expect(lines.map(\.kind) == [.same, .removed, .added, .same])
    #expect(lines.map(\.text) == ["Oi, Paulo!", "Vou sim.", "Chego ao meio-dia.", "Abraço"])
}

@Test func aMessageOfTodayIsToldByItsHourAndOfYesterdayByTheWord() {
    var calendar = Calendar(identifier: .gregorian)
    calendar.timeZone = TimeZone(identifier: "America/Sao_Paulo") ?? .gmt
    let words = words(for: "pt")
    let pt = Locale(identifier: "pt_BR")
    let now = Date(timeIntervalSince1970: 1_800_000_000)
    let at = { (date: Date) in Int64(date.timeIntervalSince1970 * 1000) }

    #expect(words.when(0, locale: pt, now: now, calendar: calendar).isEmpty)
    #expect(words.when(at(now), locale: pt, now: now, calendar: calendar).contains(":"))
    #expect(words.when(at(now - 86_400), locale: pt, now: now, calendar: calendar) == words.yesterday)
    #expect(words.when(at(now - 30 * 86_400), locale: pt, now: now, calendar: calendar).contains("/"))
}
