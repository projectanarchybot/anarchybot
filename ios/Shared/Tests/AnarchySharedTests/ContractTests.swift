// Every name the app sends or reads is one the server has. It fails when a side changes without the other.
import Foundation
import Testing

@testable import AnarchyShared

private func source(_ file: String) throws -> String {
    var root = URL(fileURLWithPath: #filePath)
    for _ in 0..<5 { root.deleteLastPathComponent() }
    return try String(contentsOf: root.appendingPathComponent("crates/server/src/\(file)"), encoding: .utf8)
}

/// The variants of an enum of the server, as they are named on the wire.
private func variants(_ name: String, of file: String = "wire.rs") throws -> Set<String> {
    let after = try #require(source(file).components(separatedBy: "enum \(name)").dropFirst().first)
    let body = try #require(
        after.components(separatedBy: "{\n").dropFirst().joined(separator: "{\n").components(separatedBy: "\n}").first)
    var found: Set<String> = []
    for line in body.split(separator: "\n") where line.hasPrefix("    ") && !line.hasPrefix("     ") {
        let word = line.dropFirst(4).prefix { $0.isLetter || $0.isNumber }
        if let first = word.first, first.isUppercase {
            found.insert(first.lowercased() + word.dropFirst())
        }
    }
    return found
}

@Test func theServerHasEveryCommandTheAppSends() throws {
    let had = try variants("Command")
    #expect(commandsSent.filter { !had.contains($0) } == [])
}

@Test func theServerStillSaysEveryEventTheAppReads() throws {
    let said = try variants("Notice").union(variants("Change"))
    #expect(eventsRead.filter { !said.contains($0) } == [])
}

@Test func theServerStillSaysEveryNewsOfACall() throws {
    let said = try variants("News", of: "talking.rs")
    #expect(callNewsRead.filter { !said.contains($0) } == [])
}

@Test func whatTheAppDoesNotKnowIsIgnored() {
    let unknown = Data(#"{"type":"from_the_future","conversationId":"c","seq":3,"more":{}}"#.utf8)

    #expect(decodeFrame(unknown) == .change(seq: 3, conversationId: "c", event: .other))
    #expect(decodeFrame(Data(#"{"type":"another"}"#.utf8)) == nil)
}

@Test func aCommandGoesWithItsNumberAndItsNamesInOrder() {
    let sent = Commands.send("c", messageId: "m", text: "oi").frame(3)

    #expect(sent == #"{"conversationId":"c","message":{"id":"m","text":"oi"},"request":3,"type":"send"}"#)
}
