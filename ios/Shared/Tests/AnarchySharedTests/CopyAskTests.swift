// The request of another server of the account for the backup kept on this one.
import Foundation
import Testing

@testable import AnarchyShared

// It catches the request lost on the way in, which would leave the other server waiting with nothing on screen,
// and the request shown to who is not the owner.
@Test func theRequestForABackupReachesTheOwnerOnly() throws {
    let sent = #"{"anywhere":{"copyAsked":{"id":"1","label":"Reserva","replaces":"Loja"}}}"#
    var state = TeamState()
    #expect(state.owns)
    state.workspace = try JSONDecoder().decode(Workspace.self, from: Data(sent.utf8))

    let asked = state.workspace?.anywhere?.copyAsked

    #expect(asked?.label == "Reserva")
    #expect(asked?.replaces == "Loja")
    let member = #"{"me":{"id":"2","role":"member"}}"#
    state.workspace = try JSONDecoder().decode(Workspace.self, from: Data(member.utf8))
    #expect(!state.owns)
}
