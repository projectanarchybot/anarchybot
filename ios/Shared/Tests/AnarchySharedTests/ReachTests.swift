// From where this server is reached, the other servers, the backup kept elsewhere and what people reported.
import Foundation
import Testing

@testable import AnarchyShared

private func read<Read: Decodable>(_ type: Read.Type, _ sent: String) throws -> Read {
    try JSONDecoder().decode(type, from: Data(sent.utf8))
}

// It catches an answer of the server that the screen could not read, and stayed empty.
@Test func whereItIsReachedFromIsRead() throws {
    let local = try read(ReachPlaces.self, #"{"local":"x","needsCode":false}"#)
    #expect(local.account == nil)
    let places = try read(ReachPlaces.self, #"{"account":{"name":"casa","preparing":false,"sure":true}}"#)
    #expect(places.account?.name == "casa" && places.account?.strange == false)
    let servers = try read(OtherServers.self, #"{"listed":true,"servers":[{"name":"n","label":"Casa"}]}"#)
    #expect(servers.listed && servers.servers.first?.online == false)
    let copies = try read(OutsideCopies.self, #"{"sends":true,"kind":"server","failed":false,"takes":false}"#)
    #expect(copies.sends && copies.sentAt == nil && copies.server == "")
    let reports = try read(
        [ReportedAnswer].self, #"[{"id":1,"at":2,"by":"","bot":"Lia","text":"t","reason":"wrong","note":""}]"#)
    #expect(reports.first?.bot == "Lia")
}

// It catches the server one is on taken for another one, and a confirmation sent where none was given.
@Test func theServersAreToldApart() {
    let kept = [
        NamedServer(id: "1", name: "Casa", address: "https://casa.exemplo.com/"),
        NamedServer(id: "2", name: "Loja", address: "https://loja.exemplo.com"),
    ]
    #expect(hereAmong(kept, origin: "https://casa.exemplo.com")?.id == "1")
    #expect(hereAmong(kept, origin: "https://outra.exemplo.com") == nil)
    #expect(Command.copyToServer("n", confirmed: false).fields["confirmed"] == nil)
    #expect(Command.copyToServer("n", confirmed: true).fields["confirmed"] == .flag(true))
}
