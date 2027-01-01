// Coming in as a test does, by the code the program says on its terminal: the app itself comes in by the
// account. The walks of the app take this file too.
import AnarchyShared
import Foundation

#if canImport(FoundationNetworking)
    import FoundationNetworking
#endif

/// Asks the server at `origin` to come in with this, the code or an invitation: the status and the cookie.
func knocked(_ origin: String, _ body: [String: Value]) async throws -> (status: Int, cookie: String?) {
    guard let url = URL(string: "\(origin)/session") else { throw URLError(.badURL) }
    var knock = URLRequest(url: url)
    knock.httpMethod = "POST"
    knock.httpShouldHandleCookies = false
    knock.setValue(origin, forHTTPHeaderField: "Origin")
    knock.setValue("application/json", forHTTPHeaderField: "Content-Type")
    knock.httpBody = try JSONEncoder().encode(body)
    let (_, response) = try await URLSession(configuration: .ephemeral).data(for: knock)
    guard let response = response as? HTTPURLResponse else { throw URLError(.badServerResponse) }
    let set = response.value(forHTTPHeaderField: "Set-Cookie")
    return (response.statusCode, set.map { String($0.prefix { $0 != ";" }) })
}
