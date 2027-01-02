// Who came in, how the bots work, what runs now and what is kept for the person when the limit is short.
import Foundation
import Testing

@testable import AnarchyShared

private let pages = pageWords(for: "pt")

// It catches "what the computer can take" left out of the pace, which the server would refuse.
@Test func thePaceIsSentWhole() {
    var pace = WorkPace(atOnce: nil, planFirst: true, learns: false, outsideOnTouch: true, shortcuts: false)
    #expect(Command.setPace(pace).fields["pace"]?["atOnce"] == .nothing)
    pace.atOnce = 2
    #expect(Command.setPace(pace).fields["pace"]?["atOnce"] == .number(2))
    #expect(Command.setPace(pace).fields["pace"]?["planFirst"] == .flag(true))
    #expect(Command.setSpare(nil, at: 0).fields.isEmpty)
    #expect(Command.setSpare(SpareModel(engine: "codex", model: "m"), at: 5).fields["at"] == .number(5))
    #expect(paceCounts(3) == [1, 2, 3, 4, 8] && paceCounts(nil) == [1, 2, 4, 8] && paceCounts(4) == [1, 2, 4, 8])
}

// It catches a line of the record that names the wrong person, or says by whom to who did it to themselves.
@Test func theRecordSaysWhoAndFromWhere() throws {
    let sent = #"{"id":7,"at":1,"personId":"b","by":"b","kind":"invited","device":"Safari","place":"away"}"#
    var line = try JSONDecoder().decode(LoginLine.self, from: Data(sent.utf8))
    #expect(line.title("Bia", pages) == "Bia entrou por convite")
    #expect(line.detail(when: "ontem", by: nil, pages) == "ontem, Safari, de fora")
    line.kind = "wrongCode"
    line.times = 3
    #expect(line.title("", pages) == "3 tentativas de acesso incorretas")
    #expect(recordFile([("a \"b\"", "c")]) == "\"a \"\"b\"\"\",\"c\"")
}

// It catches a program said to run for nothing, or for hours in seconds.
@Test func howLongAProgramRunsIsSaidInOneUnit() {
    #expect(lasting(1) == "1 min" && lasting(3599) == "59 min")
    #expect(lasting(3600) == "1 h" && lasting(86_400 * 3) == "3 d")
}
