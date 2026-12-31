// What only an iPhone can show: the keychain.
import AnarchyShared
import Testing

@testable import Anarchy

@MainActor
@Test func theEntryAndTheAccountAreKeptAndForgottenTogether() {
    // The first look only marks the app as started.
    _ = Keeper.server()
    let server = Server(origin: "https://casa.exemplo.com", cookie: "anarchy=a", computer: 7, label: "Casa")
    let signed = Signed(token: "t", email: "marina@exemplo.com")

    Keeper.keep(server)
    Keeper.Safe().sign(signed)
    #expect(Keeper.server() == server)
    #expect(Keeper.Safe().signed() == signed)

    Keeper.forget()
    #expect(Keeper.server() == nil)
    #expect(Keeper.Safe().signed() == nil)
}
