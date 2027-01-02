import XCTest

// What the settings used to open the browser for, each done in the app and undone, with its pictures in the
// light, in the dark and with the largest letters. It is on the server of the walk, which goes on as it was.
@testable import AnarchyShared

extension FlowsTests {
    /// Runs after the others: being away, the rules, the channels and the things of the server.
    func testITheSettingsTheAppDraws() throws {
        continueAfterFailure = false
        let (port, code) = try server()
        try startIn(port, code)
        try awayAndBack()
        try aRuleAddedAndRemoved()
        try tryingTheChannels()
        try seeingToTheMachine("")
        try aPasswordKeptAndForgotten()
        try seeingToWhatIsKept("")
        try inOtherLooks {
            try seeingToTheMachine($0)
            try seeingToWhatIsKept($0)
        }
        XCTAssertEqual(nameless, [])
    }

    private func toSettings(_ section: String) {
        tap(tab("apps"))
        tap(button(said.settings))
        tap(element("section-\(section)"))
    }

    private func outOfSettings() {
        back()
        back()
    }

    private func awayAndBack() throws {
        toSettings("perfil")
        tap(element("setAway"))
        seen(element("startAway"))
        picture("configuracoes-ausencia")
        try everythingIsNamed(on: "configuracoes-ausencia", underASheet: true)
        tap(element("startAway"))
        seen(element("comeBack"))
        picture("configuracoes-ausente")
        tap(element("comeBack"))
        seen(element("setAway"))
        outOfSettings()
    }

    private func aRuleAddedAndRemoved() throws {
        let pages = pageWords(for: "pt")
        let rule = "Responder sempre em tópicos"
        toSettings("permissoes")
        write(rule, in: "ruleText")
        tap(element("addRule"))
        let remove = button(pages.rules_remove(rule))
        seen(remove)
        picture("configuracoes-regra")
        tap(remove)
        gone(remove)
        outOfSettings()
    }

    private func tryingTheChannels() throws {
        toSettings("avisos")
        seen(element("level-all"))
        tap(element("testNotices"))
        app.swipeUp()
        picture("configuracoes-avisos-testados")
        seen(element("changeSound"))
        try leftAsItWas("changeSound", showing: element("chime-bell"), "configuracoes-som")
        try leftAsItWas("changeExceptions", showing: element("addException"), "configuracoes-excecoes")
        tap(element("otherApp"))
        tap(element("setUpTell"))
        seen(element("tellLink"))
        picture("configuracoes-outro-app")
        try everythingIsNamed(on: "configuracoes-outro-app", underASheet: true)
        tap(button(said.cancel))
        gone(element("tellLink"))
        tap(button(said.close))
        gone(element("setUpTell"))
        outOfSettings()
    }

    /// Opens what a row raises, looks at it and closes it.
    private func leftAsItWas(_ identifier: String, showing shown: XCUIElement, _ name: String) throws {
        tap(element(identifier))
        seen(shown)
        picture(name)
        try everythingIsNamed(on: name, underASheet: true)
        tap(button(said.close))
        gone(shown)
    }

    private func seeingToTheMachine(_ look: String) throws {
        toSettings("servidor")
        tap(element("renameServer"))
        seen(element("saveServerName"))
        picture("configuracoes-servidor-nome\(look)")
        try everythingIsNamed(on: "configuracoes-servidor-nome\(look)", underASheet: true)
        tap(button(said.cancel))
        gone(element("saveServerName"))
        app.swipeUp()
        try leftAsItWas("serverSpace", showing: button(said.close), "configuracoes-armazenamento\(look)")
        try leftAsItWas("serverZone", showing: element("zoneSearch"), "configuracoes-fuso\(look)")
        tap(element("serverRest"))
        seen(element("careAlone"))
        picture("configuracoes-servidor-mais\(look)")
        try everythingIsNamed(on: "configuracoes-servidor-mais\(look)", underASheet: true)
        tap(element("careAlone"))
        seen(element("closeAlone"))
        picture("configuracoes-sozinho\(look)")
        tap(element("closeAlone"))
        gone(element("closeAlone"))
        tap(element("oldChats"))
        seen(element("closeOld"))
        picture("configuracoes-antigas\(look)")
        tap(element("closeOld"))
        gone(element("closeOld"))
        tap(button(said.close))
        gone(element("careAlone"))
        outOfSettings()
    }

    private func aPasswordKeptAndForgotten() throws {
        let pages = pageWords(for: "pt")
        let site = "exemplo.com"
        toSettings("dados")
        tap(element("addPassword"))
        write(site, in: pages.sites_site)
        write("marina", in: pages.sites_user)
        write("uma senha", in: pages.sites_password)
        picture("configuracoes-senha-nova")
        try everythingIsNamed(on: "configuracoes-senha-nova", underASheet: true)
        tap(element("keep"))
        let menu = button(pages.sites_more(site))
        seen(menu)
        picture("configuracoes-senha-guardada")
        tap(menu)
        tap(button(pages.sites_forget))
        tap(element("confirm"))
        gone(menu)
        outOfSettings()
    }

    /// Each form opened, looked at and closed with nothing changed.
    private func seeingToWhatIsKept(_ look: String) throws {
        let pages = pageWords(for: "pt")
        toSettings("dados")
        picture("configuracoes-dados-cartoes\(look)")
        try leftBy(said.cancel, "data-contact", showing: element(pages.sites_name), "configuracoes-contato\(look)")
        try leftBy(said.cancel, "data-card", showing: element("cardNumber"), "configuracoes-cartao\(look)")
        outOfSettings()
        toSettings("dispositivos")
        seen(element("downloadRecord"))
        picture("configuracoes-registro\(look)")
        outOfSettings()
        toSettings("bots")
        try leftBy(said.cancel, "changeAtOnce", showing: element("keep"), "configuracoes-ritmo\(look)")
        outOfSettings()
        toSettings("provedores")
        try leftBy(said.cancel, "changeKept", showing: element("keep"), "configuracoes-aperto\(look)")
        outOfSettings()
        toSettings("servidor")
        seen(element("copyElsewhere"))
        picture("configuracoes-backup-externo\(look)")
        outOfSettings()
        toSettings("perfil")
        try leftBy(said.cancel, "editProfile", showing: element("yourName"), "configuracoes-voce\(look)")
        outOfSettings()
    }

    private func leftBy(_ leave: String, _ identifier: String, showing shown: XCUIElement, _ name: String) throws {
        tap(element(identifier))
        seen(shown)
        picture(name)
        try everythingIsNamed(on: name, underASheet: true)
        tap(button(leave))
        gone(shown)
    }
}
