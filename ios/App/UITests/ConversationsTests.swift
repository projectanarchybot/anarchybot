// The list of conversations and one conversation: a folder, the search, a new channel, the pin, the reply and the
// quick note, by the taps the person has.
import AnarchyShared
import XCTest

extension FlowsTests {
    func testGTheConversations() throws {
        continueAfterFailure = false
        let (port, code) = try server()
        let (other, _) = try another(port: port, code: code)
        try finished {
            _ = await other.addBot(name: "Rui", does: "Cuida das compras", shape: "arch", color: "blue")
            await other.stop()
        }
        try startIn(port, code)
        aFolder()
        searched("")
        aChannel()
        replied()
        noted()
        inOtherLooks { look in
            tap(tab("conversas"))
            seen(contact("echo canal"))
            picture("conversas-lista\(look)")
            XCTAssertNoThrow(try everythingIsNamed(on: "conversas-lista"))
            searched(look)
            tap(button(said.newConversation))
            seen(element("newText"))
            picture("conversas-novo-canal\(look)")
            XCTAssertNoThrow(try everythingIsNamed(on: "conversas-novo-canal"))
            back()
            tap(contact("echo canal"))
            seen(element("ask"))
            picture("conversas-conversa\(look)")
            XCTAssertNoThrow(try everythingIsNamed(on: "conversas-conversa"))
            back()
        }
        XCTAssertEqual(nameless, [])
    }

    private func aFolder() {
        tap(tab("conversas"))
        tap(button(said.newFolder))
        write("Casa", in: "listName")
        tap(button(pageWords(for: "pt").things_keep))
        tap(contact("Casa"))
        seen(text(said.folders_empty))
        picture("conversas-pasta")
        back()
    }

    private func searched(_ look: String) {
        tap(button(said.openSearch))
        write("@Ru", in: "searchField")
        seen(contact(said.contacts_talkTo("Rui")))
        picture("conversas-procurar\(look)")
        XCTAssertNoThrow(try everythingIsNamed(on: "conversas-procurar"))
        back()
    }

    private func aChannel() {
        tap(button(said.newConversation))
        seen(element("newText"))
        tap(button(said.addAgent))
        tap(button("Rui"))
        write("echo canal", in: "newText")
        picture("conversas-novo-canal-escrito")
        tap(element("start"))
        seen(element("ask"))
        back()
        seen(contact("echo canal")).press(forDuration: 1.2)
        picture("conversas-menu")
        tap(button(said.arrange_pin))
        seen(contact("echo canal"))
        picture("conversas-fixado")
    }

    private func replied() {
        tap(contact("Rui"))
        say("echo bom dia")
        let pages = pageWords(for: "pt")
        seen(element("answerHead")).press(forDuration: 1.2)
        tap(button(pages.conversing_reply))
        seen(button(pages.conversing_drop))
        picture("conversas-responder")
        tap(button(pages.conversing_drop))
        back()
    }

    private func noted() {
        opening("listas")
        tap(element("note"))
        write("paguei 30 de café", in: "noteText")
        picture("conversas-anotar")
        tap(element("saveNote"))
        seen(element("note"))
        back()
    }
}
