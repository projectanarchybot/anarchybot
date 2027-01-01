// From the touch on "Conectar" to the person back from the sign-in. It catches a second touch that asks
// twice, a sheet closed by the person that looks linked, a page that is not the server's own opened with
// the session, and an answer of one service shown on the page of another.
import Foundation
import Testing

@testable import AnarchyShared

private actor Imitated: Linker {
    var next: LinkedNext? = LinkedNext(state: "visit", path: "/oauth/go?state=1")
    var reason: String?
    var page: URL? = URL(string: "https://provider.example.com/sign-in")
    var refusedAtTheEnd: String?
    var finished: [String] = []
    var asked: [String] = []

    init() {}

    func answers(_ next: LinkedNext?, reason: String? = nil) {
        self.next = next
        self.reason = reason
    }

    func gives(_ page: URL?, end: String? = nil) {
        self.page = page
        refusedAtTheEnd = end
    }

    func linkService(_ key: String, house: Bool) async -> (LinkedNext?, String?) {
        asked.append("\(key) \(house)")
        return (next, reason)
    }

    func signInPage(_: String) async -> URL? { page }

    func finishSignIn(_ link: URL) async -> String? {
        finished.append(link.absoluteString)
        return refusedAtTheEnd
    }

    func readStore() async {}
}

private let back = URL(string: "anarchybot://signin/return?code=1")

@MainActor @Test func signingInAndComingBackFinishesTheLink() async {
    let server = Imitated()
    let linking = Linking()
    linking.open("todoist")

    await linking.start(server, house: true) { _ in back }

    #expect(linking.step == .idle)
    #expect(linking.failure == nil)
    #expect(await server.asked == ["todoist true"])
    #expect(await server.finished == ["anarchybot://signin/return?code=1"])
}

@MainActor @Test func aSheetClosedByThePersonIsSaidAndNothingIsFinished() async {
    let server = Imitated()
    let linking = Linking()
    linking.open("todoist")

    await linking.start(server, house: false) { _ in nil }

    #expect(linking.step == .closed)
    #expect(await server.finished == [])
}

@MainActor @Test func whatTheServerSaysIsShownInPlaceOfASignIn() async {
    let server = Imitated()
    let linking = Linking()
    linking.open("figma")

    await server.answers(LinkedNext(state: "unwelcome"))
    await linking.start(server, house: false) { _ in back }
    #expect(linking.step == .unwelcome)

    await server.answers(LinkedNext(state: "atTheComputer"))
    await linking.start(server, house: false) { _ in back }
    #expect(linking.step == .atTheComputer)
    #expect(await server.finished == [])
}

@MainActor @Test func aRefusalStaysToBeReadAndTriedAgain() async {
    let server = Imitated()
    let linking = Linking()
    linking.open("todoist")

    await server.answers(nil, reason: "role")
    await linking.start(server, house: false) { _ in back }

    #expect(linking.step == .idle)
    #expect(linking.failure == .refused("role"))
}

@MainActor @Test func aPageThatCannotBeOpenedIsAFailureAndNotAWait() async {
    let server = Imitated()
    let linking = Linking()
    linking.open("todoist")

    await server.gives(nil)
    await linking.start(server, house: false) { _ in back }

    #expect(linking.failure == .unreachable)
    #expect(linking.step == .idle)
}

@MainActor @Test func aSecondTouchWhileTheFirstWaitsDoesNothing() async {
    let server = Imitated()
    let linking = Linking()
    linking.open("todoist")

    await linking.start(server, house: false) { _ in
        await linking.start(server, house: false) { _ in back }
        return back
    }

    #expect(await server.asked.count == 1)
}

@MainActor @Test func theAnswerOfOneServiceIsNotShownOnAnother() async {
    let server = Imitated()
    let linking = Linking()
    linking.open("todoist")
    await server.gives(URL(string: "https://provider.example.com"), end: "role")

    await linking.start(server, house: false) { _ in
        linking.open("trello")
        return back
    }

    #expect(linking.opened == "trello")
    #expect(linking.step == .idle)
    #expect(linking.failure == nil)
}

// What is offered once an account is linked is made for the bot the person chose, and only then.
@Test func whatIsOfferedAfterTheEmailIsMadeForTheChosenBot() {
    let offers = linkedOffers(mail: true, words(for: "pt"), pageWords(for: "pt"))

    let made = offers.map { $0.command("one", "nina", "America/Sao_Paulo") }

    #expect(made.map(\.type) == ["putRoutine", "putAutomation", "putAutomation"])
    #expect(made[0].fields["routine"]?["when"]?["at"]?.string == "08:40")
    #expect(made[0].fields["routine"]?["agentId"]?.string == "nina")
    #expect(made[1].fields["automation"]?["onlyIf"]?["kind"]?.string == "sentence")
}

@Test func beforeAnEventTheHourAheadIsSaid() {
    let offers = linkedOffers(mail: false, words(for: "pt"), pageWords(for: "pt"))

    let made = offers.last?.command("one", "nina", "UTC")

    #expect(made?.fields["automation"]?["event"]?.string == "event_soon")
    #expect(made?.fields["automation"]?["with"]?["before"]?.string == "60")
}
