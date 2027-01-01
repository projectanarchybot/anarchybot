// What the store decides about its services. It catches a service shown as linked when it waits for the
// person, the house's account used in place of their own, a level sent that nobody changed and a way back
// into the app taken from an address that is not one.
import Foundation
import Testing

@testable import AnarchyShared

private let todoist = ListedService(key: "todoist", name: "Todoist", address: "https://ai.todoist.net/mcp")
private let obsidian = ListedService(
    key: "obsidian", name: "Obsidian", address: "http://127.0.0.1:27123/mcp/", enters: "local")
private let services = [todoist, obsidian]

@Test func aListChangesWhatItNamesAndAddsWhatIsNew() {
    var moved = todoist
    moved.address = "https://new.example.com/mcp"
    let added = ListedService(key: "new", name: "New", address: "https://new.example.com")

    #expect(services.withList(StoreList(services: [moved, added])) == [moved, obsidian, added])
    #expect(services.withList(nil) == services)
}

@Test func theOwnAccountComesBeforeTheHouses() {
    let house = Connector(id: "h", service: "todoist")
    let mine = Connector(id: "m", service: "todoist", mine: true)

    #expect(linkOf(todoist, [house, mine]) == mine)
    #expect(linkOf(todoist, [house]) == house)
    // Added by hand at the same address, with no key of the store.
    #expect(linkOf(todoist, [Connector(id: "a", address: todoist.address)])?.id == "a")
    #expect(linkOf(todoist, [Connector(id: "k", address: todoist.address, service: "other")]) == nil)
}

@Test func whatWaitsForThePersonIsNotShownAsLinked() {
    #expect(standingOf(nil) == .off)
    #expect(standingOf(Connector(id: "a", error: "signIn")) == .unfinished)
    #expect(standingOf(Connector(id: "a", error: "signInAgain")) == .ended)
    #expect(standingOf(Connector(id: "a", error: "offline")) == .wrong)
    #expect(standingOf(Connector(id: "a")) == .linked)
    let settings = StoreSettings(connectors: [Connector(id: "a", error: "signIn", service: "todoist")])
    #expect(standingIn(todoist, services, settings) == .unfinished)
    #expect(standingIn(todoist, services, nil) == .off)
}

@Test func whatIsForThisComputerShowsOnlyToItsOwner() {
    #expect(services.offeredTo(StoreSettings(), advanced: true, owns: false) == [todoist])
    #expect(services.offeredTo(StoreSettings(), advanced: true, owns: true) == services)
    let gone = StoreSettings(store: StoreList(gone: ["todoist"]))
    #expect([todoist].offeredTo(gone, advanced: true, owns: true) == [])
}

@Test func whatWasAddedByHandIsNotOfTheStore() {
    let own = Connector(id: "a", address: "https://own.example.com")
    let local = Connector(id: "l", address: obsidian.address)

    #expect(ownOf(services, [own, local, Connector(id: "s", service: "todoist")]) == [own])
}

@Test func onlyWhatThePersonChangedIsSent() {
    let saved = [BotLevel(agentId: "a", level: "reads"), BotLevel(agentId: "b", level: "asks")]
    let chosen = ["a": "reads", "b": "none", "c": "does"]

    let sent = changedLevels(saved, chosen)

    #expect(sent == [BotLevel(agentId: "b"), BotLevel(agentId: "c", level: "does")])
}

@Test func searchForgetsAccents() {
    #expect(plain("Reuniões e Agenda") == "reunioes e agenda")
}

@Test func onlyTheWayBackOfASignInIsFollowed() {
    let back = "anarchybot://signin/return?code=1&state=2"

    #expect(
        signInAddress("https://casa.example.com", back) == "https://casa.example.com/oauth/return?code=1&state=2")
    #expect(signInAddress("https://casa.example.com", "anarchybot://open/conversa/a") == nil)
    #expect(signInAddress("https://casa.example.com", "anarchybot://signin/return") == nil)
}

// The server gives the way out of its own, and only that is asked of it with the cookie.
@Test func onlyTheWayOutOfTheServerIsAsked() {
    #expect(isWayOut("/oauth/go?state=1"))
    #expect(!isWayOut("//evil.example.com/oauth/go?state=1"))
    #expect(!isWayOut("/files?x=/oauth/go"))
}

// The same highlight all week, the next on Monday.
@Test func theHighlightChangesOnMonday() {
    let sunday = Date(timeIntervalSince1970: 1_767_571_200 - 1)
    let monday = Date(timeIntervalSince1970: 1_767_571_200)
    let bots = ["a", "b", "c"].map { ReadyBot(key: $0) }

    #expect(highlightOf(bots, monday)?.key == "a")
    #expect(highlightOf(bots, sunday)?.key == "c")
    #expect(highlightOf([], monday) == nil)
}

@Test func aReadyBotSaysWhatItMayDo() {
    let pages = pageWords(for: "pt")
    let money = ReadyBot(key: "money", shelf: Reach(mail: true))

    #expect(mayOf(pages, money) == "\(pages.ready_may_mail). \(pages.ready_may_neverPays)")
    #expect(mayOf(pages, ReadyBot(key: "x", shelf: Reach())) == pages.ready_may_listsOnly)
}

// The settings of a server are told with what this app does not read, which is ignored.
@Test func theStoreReadsWhatTheSettingsSay() throws {
    let text = """
        {"connectors":[{"id":"c","name":"Todoist","service":"todoist","mine":true,
        "bots":[{"agentId":"a","level":"asks"}]}],
        "store":{"gone":["x"]},"google":{"mail":[{"name":"lia","signedIn":true}]},"more":1,
        "notices":{"discordBot":{"error":"offline"},"push":{}}}
        """

    let settings = try JSONDecoder().decode(StoreSettings.self, from: Data(text.utf8))

    #expect(settings.connectors.first?.bots == [BotLevel(agentId: "a", level: "asks")])
    #expect(settings.google.mail.first?.signedIn == true)
    #expect(settings.notices.discordBot?.error == "offline")
    #expect(settings.store?.gone == ["x"])
}

@Test func theOffersOfServicesReachTheConversation() {
    let frame = Data(
        #"{"type":"serviceOffers","conversationId":"c","personId":"owner","offers":[{"messageId":"m","service":"s"}]}"#
            .utf8)
    let offered = Conversation(id: "c")

    guard case .change(_, _, let event) = decodeFrame(frame) else {
        Issue.record("no change")
        return
    }

    #expect(offered.after(event)?.serviceOffers == [ServiceOffer(messageId: "m", service: "s")])
}

// A button that leads nowhere, the web asked of who has nothing to fill there, or a house's own
// registration that stops linking.
@Test func whatOnlyOurRegistrationOpensWaitsForIt() throws {
    let github = ListedService(key: "github", name: "GitHub", registration: "github")
    let nothing = StoreSettings()
    // As the server says it, with more than the app reads.
    let ours = try JSONDecoder().decode(
        StoreSettings.self, from: Data(#"{"entry":{"providers":["github"],"down":false}}"#.utf8))
    let own = StoreSettings(registrations: [Registration(provider: "github")])

    #expect(doorOf(github, nothing) == .soon)
    #expect(doorOf(github, ours) == .here)
    #expect(doorOf(github, own) == .here)
    #expect(doorOf(github, nil) == nil)
    let discord = ListedService(key: "discord", name: "Discord", enters: "chat", registration: "discord")
    #expect(doorOf(discord, nothing) == .web)
    #expect(doorOf(obsidian, nothing) == .web)
    #expect(doorOf(todoist, nil) == .here)
}
