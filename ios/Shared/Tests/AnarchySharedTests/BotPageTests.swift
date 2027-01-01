// What the page of a bot and the page of people make of what was read, chosen and brought in a file.
import Foundation
import Testing

@testable import AnarchyShared

private func written(_ commands: Command...) -> [Write] {
    commands.map { Write(command: $0) }
}

// A level nobody chose is the one of the level of the bot: a wrong one would show a bot allowed what it is not.
@Test(
    arguments: [
        ("read", "files", "looks"), ("careful", "messages", "prepares"), ("ask", "files", "does"),
        ("act", "messages", "does"), ("ask", "messages", "prepares"), ("act", "purchases", "prepares"),
    ])
func whatNobodyChoseIsAsTheLevelOfTheBotSays(autonomy: String, area: String, level: String) {
    #expect(usualLevel(autonomy, area) == level)
}

// One site a line or separated by commas; leaving the field empty lifts the restriction instead of blocking all.
@Test func theSitesAreReadOneByOneAndNoneMeansAny() {
    #expect(
        sites(in: "exemplo.com, loja.exemplo.com\nbanco.exemplo.com ") == [
            "exemplo.com", "loja.exemplo.com", "banco.exemplo.com",
        ])
    #expect(sites(in: " \n ") == nil)
}

// What was not chosen is not sent, or the server would keep a choice the person never made.
@Test func trustGoesWithOnlyWhatWasChosen() {
    let sent = Command.setTrust("lia", Trust(areas: ["mail": "does"])).frame(1)

    #expect(sent == #"{"agentId":"lia","request":1,"trust":{"apps":{},"areas":{"mail":"does"}},"type":"setTrust"}"#)
}

// Turning one person must keep the others, and "does not use" takes that one out only.
@Test func oneOfTheHouseIsGivenTheBotOrTakenOutOfIt() {
    let use = BotPeople(audience: "chosen", people: [BotUser(id: "bia", changes: false), BotUser(id: "theo")])

    #expect(use.giving("bia", true).people == [BotUser(id: "theo"), BotUser(id: "bia", changes: true)])
    #expect(use.giving("theo", nil).people == [BotUser(id: "bia")])
    #expect(use.giving("rui", false).audience == "chosen")
}

// The pinned ones come first, and each kind shows only its own.
@Test func whatABotMadeShowsPinnedFirstAndByKind() {
    let made = [
        Made(id: "a", kind: "text", title: "Roteiro"), Made(id: "b", kind: "photo", title: "Foto"),
        Made(id: "c", kind: "page", title: "Lista"),
    ]

    #expect(shownOf(made, kind: "all", pinned: ["c"]).map(\.id) == ["c", "a", "b"])
    #expect(shownOf(made, kind: "photo", pinned: []).map(\.id) == ["b"])
}

// What cannot be taken back offers no button, and each kind is said with its own sentence.
@Test func aDeedSaysWhatWasDoneAndWhyAndWhetherItComesBack() {
    let pages = pageWords(for: "pt")
    let sent = BotDeed(id: "d", agentId: "lia", kind: "sent", title: "Recibo", cause: "routine", back: "never")
    let noted = BotDeed(id: "n", agentId: "lia", kind: "noted", title: "Pão", cause: "yes", back: "undo")

    #expect(sent.said(pages) == pages.deeds_kinds_sent("Recibo"))
    #expect([sent.comesBack, noted.comesBack] == [false, true])
    #expect(sent.by(pages) == pages.deeds_causes_routine)
    #expect(noted.by(pages) == pages.deeds_causes_yes)
    // What no bot did is what a visit of help did.
    #expect(BotDeed(id: "h", kind: "helpPace").by(pages) == pages.deeds_help)
    #expect(BotDeed(id: "x", kind: "from_the_future", title: "Algo").said(pages) == "Algo")
}

// The order is shown at once, before the server says it back.
@Test func hidingAndPinningShowBeforeTheServerAnswers() {
    let order = Arrangement(hidden: ["ivo"], made: ["a"])

    let after = order.after(
        written(.hide(["lia"], hidden: true), .hide(["ivo"], hidden: false), .pinMade("b", true), .pinMade("a", false)))

    #expect(after.hidden == ["lia"])
    #expect(after.made == ["b"])
}

@Test func theOrderOfThePersonIsReadWithWhatIsHiddenAndPinned() {
    let sent = #"{"type":"arranged","order":{"hidden":["ivo"],"made":["a"],"way":{"sounds":true}}}"#

    guard case .arranged(let order) = decodeFrame(Data(sent.utf8)) else {
        Issue.record("not read as the order")
        return
    }
    #expect([order.hidden, order.made] == [["ivo"], ["a"]])
    #expect(order.way?.sounds == true)
}

@Test func onlyTextsOfAFolderOfAnotherProgramAreRead() {
    #expect(isBotFile("skills/Conta.MD"))
    #expect(isBotFile("lia.bot.json"))
    #expect(!isBotFile("foto.png"))
    #expect(!isBotFile("a/node_modules/b.json"))
    #expect(!isBotFile(".git/config.json"))
}

// What an attachment holds goes up on its own: sent inside the file it would pass what the server takes.
@Test func anAttachmentOfASkillIsTakenOutAndNamedByWhatWasKept() throws {
    let text = #"{"bots":[{"skills":[{"files":[{"name":"a.txt","data":"b2k="}]}]}]}"#

    let slimmed = slim(BotSource(path: "lia.bot.json", text: text))

    let attached = try #require(slimmed.carried.first)
    #expect(attached.name == "a.txt")
    #expect(attached.bytes() == Data("oi".utf8))
    #expect(!slimmed.source.text.contains("b2k="))
    #expect(slimmed.kept(["kept"]).text.contains(#""id":"kept""#))
    #expect(!slimmed.kept(["kept"]).text.contains("b2k="))
}

@Test func aFileThatIsNotOfOursGoesAsItIs() {
    let source = BotSource(path: "a.bot.json", text: "nada")

    #expect(slim(source).source == source)
}

@Test(
    arguments: [
        (0, Int64(0), "notOurs"), (101, Int64(1), "tooMany"), (1, largestBotFiles + 1, "tooBig"),
    ])
func filesThatCannotBeReadSayWhy(files: Int, bytes: Int64, why: String) {
    #expect(problemOfBotFiles(files, bytes: bytes) == why)
}

@Test func theNotesOfAMemoryAreCountedByTheirLines() {
    #expect(notesIn("- a\n2. b\ntitle\n• c") == 3)
}

@Test func theNameOfAFileOfBotsKeepsOnlyWhatAFileTakes() {
    #expect(botFileName("Nina / Casa?", fallback: "bot") == "Nina  Casa.bot.json")
    #expect(botFileName("???", fallback: "bot") == "bot.bot.json")
}

// An invitation gives neither the administrator nor a named role, and a link for several takes 2 to 50.
@Test func whoCanBeInvitedAsAndHowManyTakeALink() {
    #expect(invitedRoles == ["member", "viewer"])
    #expect(placesOfALink == 2...50)
}

@Test func aNamedRoleIsReadAndSentWhole() throws {
    let role = try JSONDecoder().decode(
        NamedRole.self, from: Data(#"{"id":"r","name":"Casa","role":"member","answers":true,"bots":["lia"]}"#.utf8))

    #expect([role.answers] == [true])
    #expect(role.bots == ["lia"])
    #expect(
        Command.putRole(NamedRole(id: "r", name: "Casa", role: "member", answers: false)).frame(2)
            == #"{"named":{"answers":false,"id":"r","name":"Casa","role":"member"},"request":2,"type":"putRole"}"#)
}

// Money is said as the person reads it; with nothing chosen, paying stays with the person.
@Test func payingIsWithThePersonUntilAValueIsChosen() {
    let words = words(for: "pt")
    let pages = pageWords(for: "pt")

    #expect(PayAlone().said(words, pages) == pages.trust_pay)
    let chosen = PayAlone(choice: PayChoice(currency: "BRL", eachLimit: 5_000, dayLimit: 20_000))
    #expect(chosen.said(words, pages) == pages.payAlone_upTo("R$ 50", "R$ 200"))
}

// The voice is spoken raw by the server; a player of the system takes it only with a header in front.
@Test func spokenSoundGetsTheHeaderAPlayerTakes() {
    let wave = waveOf(Data([1, 0, 2, 0]), rate: 24_000)

    #expect(wave.count == 48)
    #expect(String(decoding: wave.prefix(4), as: UTF8.self) == "RIFF")
    #expect(Array(wave[24..<28]) == [0xC0, 0x5D, 0, 0])
    #expect(Array(wave.suffix(4)) == [1, 0, 2, 0])
}
