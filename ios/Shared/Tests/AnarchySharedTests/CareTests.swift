// Looking after the server and signing the providers of AI in: what the server says and what the screens
// make of it.
import Foundation
import Testing

@testable import AnarchyShared

private func read<Value: Decodable>(_: Value.Type, _ text: String) throws -> Value {
    try JSONDecoder().decode(Value.self, from: Data(text.utf8))
}

private let words = AnarchyShared.words(for: "pt")
private let pages = pageWords(for: "pt")

// It catches a card that says nothing, or the wrong thing, of a server older or newer than the app.
@Test func theSettingsOfAnOlderServerAreStillRead() throws {
    let settings = try read(ServerSettings.self, "{}")

    #expect(settings.accounts.isEmpty)
    #expect(settings.sessions.isEmpty)
    #expect(settings.terminal == nil)
    #expect(settings.backup == nil)
}

// It catches a field renamed on the way, which would empty a card of the settings.
@Test func theSettingsCarryAccountsProgramsDevicesAndBackups() throws {
    let settings = try read(
        ServerSettings.self,
        """
        {"accounts":[{"id":"claude","engine":"claude","chosen":true,"account":"login","command":"claude"}],
         "engines":[{"engine":"claude","installed":true,"version":"1.2","broken":true}],
         "sessions":[{"id":"1","name":"Telefone","at":5,"current":true}],
         "backup":{"at":9,"failed":true,"copies":[{"name":"c","at":7,"bytes":3,"before":true}]},
         "limitUsd":20,"dayLimitUsd":2,"terminal":{"needsCode":true}}
        """)

    #expect(settings.accounts.first?.command == "claude")
    #expect(settings.engines.first?.broken == true)
    #expect(settings.sessions.first?.current == true)
    #expect(settings.backup?.copies.first?.before == true)
    #expect(settings.dayLimitUsd == 2)
    #expect(settings.terminal?.needsCode == true)
}

// It catches a server being removed, about to restart or paused that the screens do not hear of.
@Test func theWorkspaceSaysHowTheServerStands() throws {
    let workspace = try read(
        Workspace.self,
        """
        {"botsPaused":true,"removal":{"at":9,"download":true,"programGoes":true},
         "restarting":{"at":3,"update":true},"wasOut":{"from":1,"at":2,"why":"power"}}
        """)

    #expect(workspace.botsPaused)
    #expect(workspace.removal?.download == true)
    #expect(workspace.removal?.erasing == false)
    #expect(workspace.restarting?.update == true)
    #expect(workspace.wasOut?.why == "power")
}

// It catches the button of a row of an account doing another thing than the one of Android.
@Test func eachAccountHasTheButtonOfItsState() {
    let chosen = ProviderAccount(id: "claude", engine: "claude", chosen: true, command: "claude")
    let present = ServerEngine(engine: "claude", installed: true)
    let missing = ServerEngine(engine: "claude")
    let going = Installation(id: "claude", done: 1, total: 4)
    var failed = going
    failed.failed = "download"

    #expect(deed(of: chosen, missing, nil, signsIn: true) == .install)
    #expect(deed(of: chosen, present, nil, signsIn: true) == .enter)
    #expect(deed(of: chosen, missing, going, signsIn: true) == .stop)
    #expect(deed(of: chosen, missing, failed, signsIn: true) == .retry)
    let broken = ServerEngine(engine: "claude", installed: true, broken: true)
    #expect(deed(of: chosen, broken, nil, signsIn: true) == .repair)
    #expect(deed(of: chosen, missing, nil, signsIn: false) == .noKey)
    var signed = chosen
    signed.account = "login"
    #expect(deed(of: signed, present, nil, signsIn: true) == .inUse)
    signed.chosen = false
    #expect(deed(of: signed, present, nil, signsIn: true) == .ready)
}

// It catches the line under the name of an account saying it is signed in when it is not.
@Test func theLineOfAnAccountSaysHowItStands() {
    let account = ProviderAccount(id: "codex", engine: "codex", chosen: true, command: "codex")
    let present = ServerEngine(engine: "codex", installed: true)

    #expect(detail(of: account, present, nil, signsIn: true, pages) == pages.accounts_signedOut)
    #expect(detail(of: account, nil, nil, signsIn: true, pages) == pages.accounts_notInstalled)
    let key = ProviderAccount(id: "codex", engine: "codex", account: "key", keyEnd: "9f2a")
    #expect(detail(of: key, present, nil, signsIn: false, pages) == pages.services_keyEnding("9f2a"))
    let going = Installation(id: "codex", done: 1, total: 4)
    #expect(detail(of: account, nil, going, signsIn: true, pages) == pages.accounts_downloading(25))
}

// It catches a newer version offered when it is the one that was just gone back from.
@Test func theProgramLineOffersOnlyWhatIsNews() throws {
    let back = try read(ServerProgram.self, #"{"version":"1","latest":"2","wentBack":{"version":"2"}}"#)
    let newer = try read(ServerProgram.self, #"{"version":"1","latest":"2"}"#)
    let fine = try read(ServerProgram.self, #"{"version":"1","lookedAt":5}"#)

    #expect(said(of: back, pages) == pages.general_version("1"))
    #expect(said(of: newer, pages) == pages.general_ready("2"))
    #expect(said(of: fine, pages) == pages.care_server_upToDate("1"))
    #expect(said(of: nil, pages) == pages.settingsPage_loading)
}

// It catches a thing that needs the person left with no button, or a button on what is fine.
@Test func whatPuttingRightFoundHasItsButton() {
    let account = ProviderAccount(id: "claude", engine: "claude", command: "claude")

    #expect(remedy(of: FixFound(part: "disk", state: "needs", why: "full"), [account]) == .clean)
    #expect(remedy(of: FixFound(part: "database", state: "needs", why: "damaged"), []) == .restore)
    #expect(remedy(of: FixFound(part: "copy", state: "needs", why: "notCopied"), []) == .copy)
    #expect(remedy(of: FixFound(part: "claude", state: "needs", why: "signedOut"), [account]) == .enter(account))
    #expect(remedy(of: FixFound(part: "claude", state: "needs", why: "notThere"), [account]) == .enter(account))
    #expect(remedy(of: FixFound(part: "codex", state: "needs", why: "notThere"), []) == .accounts)
    #expect(remedy(of: FixFound(part: "disk", state: "fine"), []) == nil)
}

// It catches a mark of the history with no words, and one of a newer server said as an empty line.
@Test func everyMarkTheServerKeepsHasItsWords() throws {
    let kinds = [
        "out", "version", "wentBack", "notWentBack", "copied", "notCopied", "repaired", "diskShort",
        "serverConfirmed", "copyHandedOver",
    ]
    for kind in kinds {
        let fields = #""at":120000,"from":60000,"why":"power","part":"disk""#
        let mark = try read(ServerMark.self, #"{"what":"\#(kind)",\#(fields)}"#)
        let happening = told(mark, words, pages)
        #expect(happening?.title.isEmpty == false, "\(kind)")
        #expect(happening?.detail.isEmpty == false, "\(kind)")
    }
    #expect(told(try read(ServerMark.self, #"{"what":"dreamed"}"#), words, pages) == nil)
}

// It catches the server removed by a name that only looks like its own, or refused for a capital.
@Test func theNameTypedMustBeTheServers() {
    #expect(names(" casa ", "Casa"))
    #expect(!names("Casa 2", "Casa"))
    #expect(!names("", "Casa"))
}

// It catches the place told finer than the request asked for.
@Test func thePlaceIsRoundedToWhatWasAsked() {
    #expect(rounded(-19.87654, for: "city") == -19.9)
    #expect(rounded(-19.87654, for: "neighbourhood") == -19.88)
    #expect(rounded(-19.87654, for: "street") == -19.877)
    #expect(rounded(-19.87654, for: "") == -19.9)
}

// It catches a limit written with a comma read wrong, and letters taken as no limit.
@Test func theLimitTypedIsAnAmountOrNothing() {
    #expect(limitTyped("") == .none)
    #expect(limitTyped("12,50") == .amount(12.5))
    #expect(limitTyped("abc") == .wrong)
    #expect(limitTyped("-5") == .wrong)
}

// It catches the confirmation of the account asked for a page that is not one.
@Test func theConfirmationIsOfWhatThePageAsks() {
    #expect(askedOf("https://exemplo.com/confirm#1.removeServer.x") == "removeServer")
    #expect(askedOf("https://exemplo.com/confirm#1") == nil)
    #expect(askedOf("https://exemplo.com/") == nil)
}

// It catches the button that opens the sign in named after the whole address.
@Test func theSiteOfASignInIsNamedByItsDomain() {
    #expect(siteOf("https://auth.openai.com/device") == "openai.com")
    #expect(siteOf("https://claude.ai/oauth?x=1") == "claude.ai")
}

// It catches a command of the account with a field the server does not read.
@Test func theCommandsOfCareCarryWhatTheServerReads() {
    #expect(Command.removeServer("Casa", copy: true).fields == ["name": .text("Casa"), "copy": .flag(true)])
    #expect(Command.setLimit(nil).fields.isEmpty)
    #expect(Command.accountCode("claude", "abc").fields == ["id": .text("claude"), "code": .text("abc")])
    #expect(Command.shareLocation("7", latitude: 1.5, longitude: 2).fields["latitude"] == .decimal(1.5))
}
