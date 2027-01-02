// Every name the app sends or reads is one the server has. It fails when a side changes without the other.
import Foundation
import Testing

@testable import AnarchyShared

private func source(_ file: String) throws -> String {
    var root = URL(fileURLWithPath: #filePath)
    for _ in 0..<5 { root.deleteLastPathComponent() }
    return try String(contentsOf: root.appendingPathComponent("crates/server/src/\(file)"), encoding: .utf8)
}

/// `wire.rs`, and the files whose commands it takes in as its own.
private func wire() throws -> String {
    let files = ["wire", "team_care", "shelf", "inside", "group", "ties", "relocating/mod"]
    return try files.map { try source("\($0).rs") }.joined()
}

/// What is between the braces of an enum of the server.
private func body(of name: String, in source: String) throws -> Substring {
    let opening = try #require(source.range(of: "enum \(name)\\b[^{]*\\{\n", options: .regularExpression))
    let rest = source[opening.upperBound...]
    return rest[..<(rest.range(of: "\n}")?.lowerBound ?? rest.endIndex)]
}

/// The variants of an enum, as they are named on the wire.
private func variants(_ name: String, in source: String) throws -> Set<String> {
    var found: Set<String> = []
    for line in try body(of: name, in: source).split(separator: "\n")
    where line.hasPrefix("    ") && !line.hasPrefix("     ") {
        let word = line.dropFirst(4).prefix { $0.isLetter || $0.isNumber }
        if let first = word.first, first.isUppercase {
            found.insert(first.lowercased() + word.dropFirst())
        }
    }
    return found
}

/// The names written out in an enum, as those of a call and of a meeting are.
private func written(_ name: String, in source: String) throws -> Set<String> {
    let renamed = try body(of: name, in: source).components(separatedBy: "rename = \"").dropFirst()
    return Set(renamed.map { String($0.prefix { $0 != "\"" }) })
}

@Test func theServerHasEveryCommandTheAppSends() throws {
    let server = try wire()
    var had: Set<String> = []
    for name in [
        "Command", "CareCommand", "TeamCareCommand", "FilesCommand", "InsideCommand", "GeneralCommand",
        "AccountCommand", "GroupCommand", "TiesCommand", "MachinesCommand",
    ] {
        had.formUnion(try variants(name, in: server))
    }
    for name in ["CallCommand", "MeetingCommand", "EntryCommand"] {
        had.formUnion(try written(name, in: server))
    }
    #expect(commandsSent.filter { !had.contains($0) } == [])
}

@Test func theServerStillSaysEveryEventTheAppReads() throws {
    let server = try wire()
    // What is told of a call has a shape of its own, apart from the others.
    let call: Set<String> = try source("talking.rs").contains(#"rename = "call""#) ? ["call"] : []
    let said = try variants("Notice", in: server).union(variants("Change", in: server)).union(call)
    #expect(eventsRead.filter { !said.contains($0) } == [])
}

@Test func theServerStillSaysEveryNewsOfACall() throws {
    let said = try variants("News", in: source("talking.rs"))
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
