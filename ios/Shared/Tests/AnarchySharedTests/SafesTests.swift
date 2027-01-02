// What the server keeps for the bots without showing it to them: sites, card, personal data, certificates,
// keys and the folder of notes.
import Foundation
import Testing

@testable import AnarchyShared

// It catches a password or a key left empty being sent, which would write nothing over the one kept.
@Test func whatWasLeftEmptyStaysAsItWas() {
    let change = Command.putSitePassword(
        SiteEntry(id: "p", site: "exemplo.com", user: "marina", password: "", agentIds: ["a"]), codeKey: nil)
    #expect(change.fields["password"] == nil && change.fields["codeKey"] == nil)
    #expect(Command.putSecret(id: "s", name: "Chave", value: "", agentIds: []).fields["value"] == nil)
    #expect(Command.putCertificate(id: "c", file: nil, password: "x", agentIds: []).fields["password"] == nil)
    #expect(Command.setNotesFolder(nil).fields.isEmpty)
}

// It catches the dots that stand for the kept key being sent as the key, or an emptied one not taking it away.
@Test func theKeyOfCodesChangesOnlyWhenWritten() {
    let dots = String(repeating: "•", count: 16)
    #expect(codeKeySent(dots, kept: true) == nil)
    #expect(codeKeySent("", kept: false) == nil)
    #expect(codeKeySent("", kept: true) == "")
    #expect(codeKeySent(dots + "AB", kept: true) == "AB")
    #expect(codeKeySent(String(dots.dropLast()), kept: true) == nil)
}

// It catches a ceiling typed wrong taking the ceiling away, and the number asked again for a new ceiling.
@Test func theCardIsChangedAsItWasTyped() {
    let kept = SavedCard(currency: "BRL", holder: "Marina", expiry: "08/29", tail: "1234")
    var typed = CardTyped(kept, language: "pt")
    typed.each = "100"
    typed.day = "abc"
    #expect(!typed.needsNumber(kept))
    let ceilings = typed.commands(kept)
    #expect(ceilings.map(\.type) == ["setCardCeilings"])
    #expect(ceilings.first?.fields["eachLimit"] == .number(10_000))
    #expect(ceilings.first?.fields["dayLimit"] == .number(0))
    typed.holder = "Bia"
    #expect(typed.needsNumber(kept))
    typed.number = "4111 1111-1111 1111"
    let all = typed.commands(kept)
    #expect(all.map(\.type) == ["putCard", "setCardCeilings"])
    #expect(all.first?.fields["number"] == .text("4111111111111111"))
    #expect(CardTyped(nil, language: "en").currency == "USD")
}

// It catches a password of a browser brought to an address that would take it unprotected, or twice.
@Test func theFileOfABrowserIsRead() {
    let file = """
        name,url,username,password\r
        a,https://www.exemplo.com/entrar,marina,um
        b,http://exemplo.com,marina,dois
        c,https://exemplo.com,marina,"tr""es, quatro"
        d,http://localhost:8080/x,bia,cinco
        e,android-app://app,bia,seis
        f,https://sem.exemplo.com,bia,
        """
    let found = passwordsIn(file) ?? []
    #expect(found.map(\.site) == ["exemplo.com", "http://localhost:8080"])
    #expect(found.first?.password == "tr\"es, quatro")
    #expect(passwordsIn("a,b\n1,2") == nil)
    #expect(isBank("itau.com.br") && isBank("bb.com") && !isBank("abb.com") && !isBank("exemplo.com"))
}

// It catches an answer of the server that the screen could not read, and stayed empty.
@Test func whatIsKeptIsRead() throws {
    func read<Read: Decodable>(_ type: Read.Type, _ sent: String) throws -> Read {
        try JSONDecoder().decode(type, from: Data(sent.utf8))
    }
    let bare = try read(KeptForBots.self, #"{"sites":[],"details":{},"hidden":[]}"#)
    #expect(bare.card == nil && bare.certificates.isEmpty && bare.details.name == "")
    let full = try read(
        KeptForBots.self,
        #"{"sites":[{"id":"1","site":"https://exemplo.com","used":{"at":5,"bot":"Lia"}}],"#
            + #""details":{},"#
            + #""card":{"currency":"BRL","holder":"M","expiry":"01/30","tail":"9"},"certificateProblem":"noKey"}"#)
    #expect(full.sites.first?.used?.bot == "Lia" && full.card?.tail == "9" && full.certificateProblem == "noKey")
    #expect(shortSite("https://exemplo.com") == "exemplo.com")
    let secret = try read(ServerSettings.self, #"{"secrets":[{"id":"1","name":"n","end":"abcd"}]}"#)
    #expect(secret.secrets.first?.end == "abcd")
    #expect(try read(NotesShelf.self, #"{"folder":null,"readable":false,"notes":0,"found":["/a"]}"#).folder == nil)
}
