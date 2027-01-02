// What the screens of the settings that used to open the web ask, read and say.
import Foundation
import Testing

@testable import AnarchyShared

private let pages = pageWords(for: "pt")
private let spoken = words(for: "pt")

// It catches a field sent empty where the server takes its absence: nobody answering, nothing leaving.
@Test func whatWasNotChosenIsNotSent() {
    let alone = Command.goAway(until: 5, delegate: nil, routines: true)
    #expect(alone.fields["delegate"] == nil)
    #expect(alone.fields["until"] == .number(5))
    #expect(Command.goAway(until: 5, delegate: "p", routines: false).fields["delegate"] == .text("p"))
    #expect(Command.leaveOld(nil).fields.isEmpty)
    #expect(Command.leaveOld(12).fields["months"] == .number(12))
    #expect(Command.setAudioDays(nil).fields.isEmpty)
    #expect(Command.takeBack(nil).fields.isEmpty)
    #expect(Command.setTimeZone(nil).fields.isEmpty)
    let kept = Command.putTell(link: nil, routines: true, flows: false, requests: true, newKey: false)
    #expect(kept.fields["link"] == nil)
    #expect(kept.fields["flows"] == .flag(false))
}

// It catches an answer of the server that the screen could not read, and stayed empty.
@Test func theAnswersOfTheServerAreRead() throws {
    func read<Read: Decodable>(_ type: Read.Type, _ sent: String) throws -> Read {
        try JSONDecoder().decode(type, from: Data(sent.utf8))
    }
    let away = try read(StandIns.self, #"{"helpers":["b"]}"#)
    #expect(away.mine == nil && away.helpers == ["b"])
    let leaves = try read(StandingLeaves.self, #"{"leaves":[{"key":"k","agentId":"a","kind":"alone"}]}"#).leaves
    #expect(leaves.map(\.kind) == ["alone"])
    #expect(try read(OldChats.self, #"{}"#).months == nil)
    let tell = try read(Tell.self, #"{"telling":{"host":"exemplo.com","flows":true},"key":"segredo"}"#)
    #expect(tell.telling?.flows == true && tell.telling?.routines == false && tell.calls.isEmpty)
    let general = try read(
        General.self, #"{"time":{"zone":"America/Recife"},"atWork":[{"agentId":"a","title":"t"}]}"#)
    #expect(general.time?.fixed == nil && general.time?.zone == "America/Recife")
    #expect(general.atWork.map(\.agentId) == ["a"])
    let program = try read(ServerProgram.self, #"{"version":"1.4","selfUpdate":true,"atNight":true}"#)
    #expect(program.selfUpdate && program.atNight && !program.packaged)
}

// It catches a way of going without asking said as nothing, as one a newer server brings.
@Test func whatGoesWithoutAskingIsSaid() {
    func leave(_ sent: String) throws -> String {
        try JSONDecoder().decode(Leave.self, from: Data(sent.utf8)).said(spoken, pages)
    }
    let of = #""key":"k","agentId":"a""#
    #expect((try? leave("{\(of),\"kind\":\"yes\",\"what\":\"Ler a agenda\"}")) == "Ler a agenda")
    #expect((try? leave("{\(of),\"kind\":\"alone\"}")) == pages.standing_alone)
    #expect(
        (try? leave("{\(of),\"kind\":\"area\",\"area\":\"mail\"}"))
            == pages.standing_area(pages.trust_areas_mail))
    #expect((try? leave("{\(of),\"kind\":\"site\",\"site\":\"exemplo.com\"}")) == pages.standing_site("exemplo.com"))
    #expect((try? leave("{\(of),\"kind\":\"depois\",\"name\":\"Novo\"}")) == "Novo")
}

// It catches a wait said in hours where it is of whole days, and the time the server has that is not offered.
@Test func howLongARequestWaitsIsSaidAndOffered() {
    let day: Int64 = 86_400_000
    #expect(waitSaid(day, pages) == pages.standing_days(1))
    #expect(waitSaid(3_600_000, pages) == pages.standing_hours(1))
    #expect(waitSaid(60_000, pages) == pages.standing_hours(1))
    #expect(waitsOffered(with: day).count == 5)
    #expect(waitsOffered(with: 2 * day).contains(2 * day))
    #expect(waitsOffered(with: 2 * day) == waitsOffered(with: 2 * day).sorted())
}

// It catches the row of the time zone saying "Horário Padrão de Brasília" where the web says "Brasília".
@Test func theNameOfAZoneIsSaidWithoutSayingItIsOne() {
    #expect(clockName("Horário Padrão de Brasília") == "Brasília")
    #expect(clockName("Horário de Brasília") == "Brasília")
    #expect(clockName("Horário do Pacífico") == "Pacífico")
    #expect(clockName("Brasilia Standard Time") == "Brasilia")
    #expect(clockName("Central Europe Time") == "Central Europe")
    #expect(clockName("UTC") == "UTC")
}
