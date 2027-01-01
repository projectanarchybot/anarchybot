// The numbers the app and the server say to each other, and what the app reads of newer versions.
import Foundation
import Testing

@testable import AnarchyShared

private func declared(_ file: String, _ pattern: String) throws -> Int {
    var root = URL(fileURLWithPath: #filePath)
    for _ in 0..<5 { root.deleteLastPathComponent() }
    let source = try String(contentsOf: root.appendingPathComponent(file), encoding: .utf8)
    let line = try #require(source.range(of: pattern + "[0-9]+", options: .regularExpression), "no \(pattern)")
    return try #require(Int(source[line].split(separator: " ").last ?? ""))
}

// A number made by hand here would let an app out that says it speaks what the server does not.
@Test func theNumbersOfTheContractAreThoseOfTheScreenAndOfTheServer() throws {
    let web = "web/src/lib/protocol.ts"
    #expect(try declared(web, "export const CONTRACT = ") == Contract.speaks)
    #expect(try declared(web, "export const LEAST_CONTRACT = ") == Contract.least)
    #expect(try declared("crates/server/src/contract.rs", "const SPEAKS: u32 = ") == Contract.speaks)
}

@Test func theGreetingSaysItsNumbersAndAServerOfBeforeThemSpeaksTheFirst() {
    let said = Data(#"{"type":"welcome","run":"r","contract":3,"least":2,"version":"1.5.0","name":"Casa"}"#.utf8)
    let told = Greeting(contract: 3, least: 2, version: "1.5.0", name: "Casa")
    #expect(decodeFrame(said) == .welcome(run: "r", me: nil, server: told))

    let before = Data(#"{"type":"welcome","run":"r"}"#.utf8)
    let silent = Greeting(contract: 1, least: 1, version: nil, name: nil)
    #expect(decodeFrame(before) == .welcome(run: "r", me: nil, server: silent))
}

@Test func onlyTwoThatReallyDoNotUnderstandEachOtherStop() {
    let app = Numbers(speaks: 3, least: 2)
    func server(_ contract: Int, _ least: Int) -> Greeting {
        Greeting(contract: contract, least: least, version: nil, name: "Casa")
    }

    #expect(app.apart(from: server(2, 1)) == nil)
    #expect(app.apart(from: server(9, 3)) == nil)
    #expect(app.apart(from: server(4, 4)) == .appTooOld)
    #expect(app.apart(from: server(1, 1)) == .serverTooOld(name: "Casa"))
}

@Test func aVersionIsNewerByItsNumbersAndNeverByItsText() {
    #expect(isNewer("1.10.0", than: "1.9.3"))
    #expect(isNewer("2.0.0", than: "1.99.99"))
    #expect(!isNewer("1.5.0", than: "1.5.0"))
    #expect(!isNewer("1.4.9", than: "1.5.0"))
    // What is not three numbers is never offered.
    #expect(!isNewer("2", than: "1.0.0"))
    #expect(!isNewer("1.x.0", than: "1.0.0"))
}

@Test func theStoreSaysWhatItHasAndNothingBeforeTheAppIsInIt() {
    let listed = Data(
        #"{"resultCount":1,"results":[{"version":"1.5.0","trackViewUrl":"https://apps.apple.com/br/app/x/id1"}]}"#.utf8)
    #expect(storeApp(in: listed) == StoreApp(version: "1.5.0", page: "https://apps.apple.com/br/app/x/id1"))
    #expect(storeApp(in: Data(#"{"resultCount":0,"results":[]}"#.utf8)) == nil)
    #expect(storeApp(in: Data("<html>".utf8)) == nil)
    // Only a page of the store is ever opened.
    let elsewhere = Data(#"{"results":[{"version":"1.5.0","trackViewUrl":"https://exemplo.com/app"}]}"#.utf8)
    #expect(storeApp(in: elsewhere) == nil)
}

@Test func whatTheServerKeepsSaysWhatChangedAndWhetherItKnowsOfALaterOne() {
    let note = #"{"icon":"bell","title":"A","text":"B"}"#
    let changes = #"{"pt":[\#(note)],"en":[]}"#
    let said = Data(#"{"version":"1.5.0","bytes":1,"sha256":"a","newer":"1.6.0","changes":\#(changes)}"#.utf8)
    let offer = serverOffer(in: said)
    #expect(offer?.newer == "1.6.0")
    // In the language of the person, or in the other: words in one are better than none.
    #expect(offer?.notes(in: "en").map(\.title) == ["A"])
}

@Test func aReportSaysWhichAnswerAndWhy() {
    let sent = Commands.report("c", messageId: "m", reason: "wrong", note: "n", answer: false).frame(4)

    let fields = #""answer":false,"conversationId":"c","messageId":"m","note":"n","reason":"wrong""#
    #expect(sent == #"{\#(fields),"request":4,"type":"reportAnswer"}"#)
}
