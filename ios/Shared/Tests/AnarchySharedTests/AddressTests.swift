import Testing

@testable import AnarchyShared

private func origin(_ written: String) -> String? {
    if case .good(let place) = address(of: written) { place.origin } else { nil }
}

@Test(arguments: [
    ("192.168.0.7:4317", "http://192.168.0.7:4317"),
    ("http://10.1.2.3/", "http://10.1.2.3"),
    ("172.31.0.1", "http://172.31.0.1"),
    ("casa.local:4317", "http://casa.local:4317"),
    ("localhost:4317", "http://localhost:4317"),
    ("http://[fd00::1]:4317", "http://[fd00::1]:4317"),
    ("casa.exemplo.ts.net", "https://casa.exemplo.ts.net"),
])
func theHouseMayBeSpokenToOverHttpAndAnyOtherNameIsTakenAsHttps(written: String, expected: String) {
    #expect(origin(written) == expected)
}

@Test(arguments: ["http://exemplo.com", "http://8.8.8.8", "http://172.32.0.1", "http://casa.local.exemplo.com"])
func anythingElseOverHttpIsRefused(written: String) {
    #expect(address(of: written) == .open)
}

@Test(arguments: ["", "uma frase qualquer", "ftp://casa.local", "http://eu:senha@casa.local"])
func whatIsNotAnAddressIsSaidSo(written: String) {
    #expect(address(of: written) == .bad)
}

@Test func theLinkOfAPairingKeepsItsPath() {
    let link = "http://192.168.0.7:4317/enter?pair=ab12"

    #expect(address(of: link) == .good(Place(origin: "http://192.168.0.7:4317", path: "/enter?pair=ab12")))
    #expect(isPairing(link))
    #expect(!isPairing("http://exemplo.com/outra"))
}
