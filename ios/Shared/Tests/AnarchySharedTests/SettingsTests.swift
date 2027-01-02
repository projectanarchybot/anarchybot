// The settings as the iPhone lists them: who sees what, what is found, where a notice leads and what the
// numbers of the year make.
import Foundation
import Testing

@testable import AnarchyShared

private let owner = Who(owns: true, manages: true, participates: true)
private let member = Who(owns: false, manages: false, participates: true)
private let viewer = Who(owns: false, manages: false, participates: false)

// It catches a section of the server shown to who is not let into it on the web.
@Test func eachRoleSeesTheSectionsOfTheWeb() {
    #expect(sections(of: owner, SettingsSection.ofServer) == [.provedores, .bots, .pessoas, .servidor])
    #expect(sections(of: member, SettingsSection.ofServer) == [.pessoas])
    #expect(sections(of: viewer, SettingsSection.ofServer) == [])
    #expect(!sections(of: viewer, SettingsSection.personal).contains(.sugestoes))
    #expect(sections(of: member, SettingsSection.personal).contains(.dispositivos))
}

// It catches a card lost on the way: each one of who owns has a section, and that section is listed.
@Test func noCardOfAPersonIsLeftWithoutASection() {
    for who in [owner, member, viewer] {
        let listed = sections(of: who, SettingsSection.personal + SettingsSection.ofServer)
        for card in SettingsCard.allCases where card.shows(who) {
            guard let section = card.section(who) else { continue }
            #expect(listed.contains(section), "\(card)")
        }
    }
}

// It catches the advanced cards named to who has the simple screens.
@Test func theAdvancedCardsWaitForTheAdvancedMode() {
    #expect(!SettingsCard.cofre.shows(owner))
    var advanced = owner
    advanced.advanced = true
    #expect(SettingsCard.cofre.shows(advanced))
}

// It catches a notice that opens only the way in, and one that opens what the person may not see.
@Test func theAddressOfANoticeOpensItsSection() {
    #expect(settingsPlace("#/configuracoes", owner) == .entry)
    #expect(settingsPlace("#/configuracoes/perfil", viewer) == .section(.perfil))
    #expect(settingsPlace("#/configuracoes/programa", owner) == .section(.servidor))
    #expect(settingsPlace("#/configuracoes/pessoas", member) == .section(.pessoas))
    #expect(settingsPlace("#/configuracoes/programa", member) == .entry)
    #expect(settingsPlace("#/configuracoes/nada", owner) == .entry)
    #expect(settingsPlace("#/uso", owner) == .section(.provedores))
    #expect(settingsPlace("#/uso", member) == .entry)
    #expect(settingsPlace("#/quadro", owner) == nil)
}

// It catches a web page opened at a card the web has no address for, which would open the way in.
@Test func theWebOpensAtTheCardOrAtItsSection() {
    #expect(SettingsCard.programa.address(owner) == "#/configuracoes/programa")
    #expect(SettingsCard.fundo.address(owner) == "#/configuracoes/aparencia")
    #expect(SettingsCard.cofre.address(owner) == "#/configuracoes/cofre")
    #expect(SettingsCard.backup.address(member) == "#/configuracoes/backup")
}

// It catches a row of the settings that still opens the browser for what the app now does itself.
@Test func whatTheAppHasAScreenOfDoesNotOpenTheWeb() {
    let done: [SettingsCard] = [
        .ausente, .sistema, .nome, .horario, .sozinho, .antigas, .regras, .confianca, .feitos, .voz, .modo, .onde,
        .dados, .senhas, .notas, .cofre, .registro, .aperto, .ritmo, .rodando,
        .lugar, .servidores, .fora, .denuncias,
    ]
    #expect(done.filter { !$0.native } == [])
    // How the browser opens is not a thing of the phone.
    #expect(SettingsCard(rawValue: "jeito") == nil)
    // Inside the app there is nothing to install.
    #expect(SettingsCard(rawValue: "instalar") == nil)
}

// It catches a search that misses what is typed without accents, or finds what the person has not.
@Test func theSearchFindsByNameAndByWhatPeopleCallIt() {
    let titles: [SettingsCard: String] = [
        .som: "Som de conclusão", .silencio: "Não perturbe", .programa: "O programa",
    ]
    let words: [SettingsCard: String] = [.silencio: "horário noite som", .som: "sino gota"]
    let found = { (typed: String, who: Who) in
        findCards(typed, who) { "\(titles[$0] ?? "") \(words[$0] ?? "")" }
    }
    #expect(found("conclusao", owner) == [.som])
    #expect(found("som", owner) == [.silencio, .som])
    #expect(found("programa", member) == [])
    #expect(found("  ", owner) == [])
}

// It catches a level read as another: what is chosen has to be what is shown.
@Test func theLevelOfNoticesIsReadFromWhatEachChannelIsTold() {
    let all = NoticeLevel.all.kinds
    #expect(levelOf(push: all, chats: []) == .all)
    #expect(levelOf(push: NoticeLevel.mine.kinds, chats: [NoticeLevel.mine.kinds]) == .mine)
    #expect(levelOf(push: all, chats: [NoticeLevel.none.kinds]) == nil)
}

// It catches a day drawn on the wrong weekday, and shares that do not follow what was spent.
@Test func theYearIsCountedAsOnTheWeb() {
    // The first of January of 2027 is a Friday.
    #expect(byWeekday(year: 2027, days: [3, 0, 5]) == [5, 0, 0, 0, 0, 3, 0])
    #expect(yearColumns(year: 2027, days: [0, 2, 1]) == [[nil, nil, nil, nil, nil, 0, 3], [2]])
    let bots = [
        YearBot(agentId: "a", requests: 1, spentUsd: 3), YearBot(agentId: "b", requests: 9, spentUsd: 1),
    ]
    #expect(shares(bots).map(\.share) == [75, 25])
    let free = [YearBot(agentId: "a", requests: 1, spentUsd: 0), YearBot(agentId: "b", requests: 3, spentUsd: 0)]
    #expect(shares(free).map(\.bot.agentId) == ["b", "a"])
    #expect(shares([YearBot(agentId: "a", requests: 0, spentUsd: 0)]).map(\.share) == [0])
}

// It catches the sound chosen elsewhere that the screen would not show.
@Test func theWayThatArrivesSaysWhichSoundIsChosen() {
    let sent = #"{"type":"arranged","order":{"way":{"sounds":true,"sound":"drop"}}}"#
    guard case .arranged(let order) = decodeFrame(Data(sent.utf8)) else {
        Issue.record("not read")
        return
    }
    #expect(order.way?.chime == .drop)
    #expect(OwnWay().chime == nil)
    #expect(OwnWay(sounds: true).chime == .bell)
    #expect(chimeWave(.bell).count == 44 + 2 * 2 * 1_984)
}
