// What only an iPhone can show: the keychain, and a server with a certificate of its own.
import AnarchyShared
import Foundation
import Testing

@testable import Anarchy

@MainActor
@Test func theEntryIsKeptAndForgotten() {
    // The first look only marks the app as started.
    _ = Keeper.server()
    let server = Server(origin: "http://192.168.0.7:4317", cookie: "anarchy=a", print: "AA:BB")

    Keeper.keep(server)
    #expect(Keeper.server() == server)
    Keeper.forget()
    #expect(Keeper.server() == nil)
}

/// ANARCHY_TLS lists addresses of a server with a certificate it made for itself, and ANARCHY_PRINT its print
/// as the system of the server computes it (ios/ci/tls).
@Test func aCertificateOfTheServersOwnIsTakenOnlyAfterItsPrintIsCompared() async throws {
    let environment = ProcessInfo.processInfo.environment
    let origins = try #require(environment["ANARCHY_TLS"], "set ANARCHY_TLS").split(separator: " ")
    let shown = try #require(environment["ANARCHY_PRINT"], "set ANARCHY_PRINT")

    for origin in origins {
        let place = Place(origin: String(origin), path: "/")
        #expect(await Door(device: "test").follow(place) == .unknown(print: shown), "\(origin)")
        let trusted = await Door(device: "test", print: shown).follow(place)
        #expect(trusted == .entered(Server(origin: place.origin, cookie: "anarchy=test", print: shown)), "\(origin)")
        let other = await Door(device: "test", print: "00").follow(place)
        #expect(other == .unreachable, "\(origin)")
    }
}
