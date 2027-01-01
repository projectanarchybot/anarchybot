// What the store asks of the server beyond its questions.
import Foundation

extension Session: Linker {
    public func linkService(_ key: String, house: Bool) async -> (LinkedNext?, String?) {
        await told(.linkService(key, house: house), "linked")
    }

    public func signInPage(_ path: String) async -> URL? {
        await door.wayOut(server, path: path)
    }

    public func finishSignIn(_ link: URL) async -> String? {
        guard let address = signInAddress(server.origin, link.absoluteString) else { return "server" }
        return await refusal(.finishSignIn(address))
    }

    public func readStore() async {
        read(Questions.storeSettings)
    }

    /// The picture of the site of a service added by hand, when the server has one.
    public func connectorIcon(_ id: String) async -> Data? {
        await door.bytes(server, path: "/connectors/\(id)/icon")
    }
}
