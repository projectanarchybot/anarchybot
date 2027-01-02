// One section of the settings on a screen of its own: what the app draws of it and, for each card only the web
// has, a line that opens the web there.
import AnarchyShared
import SwiftUI

struct SettingsPage: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let graph: Graph
    let way: Way
    let section: SettingsSection
    /// Where a notice tried from the top of the screen arrived, and why it could not be tried.
    @State var trials: [Trial] = []
    @State var untried = ""
    @State var testing = false

    var body: some View {
        let who = graph.team.who
        // A notice may have led here before the server said who this is.
        let mine = !sections(of: who, [section]).isEmpty
        // The people have a screen of their own, which is the section itself.
        if section == .pessoas && mine {
            PeopleScreen(graph: graph)
        } else {
            VStack(spacing: 0) {
                Header(title: pages.settingsSections_names[section.rawValue] ?? "") {
                    if mine { action }
                }
                ScrollView {
                    VStack(alignment: .leading, spacing: 14) {
                        Offline(graph: graph)
                        if mine {
                            parts(who)
                        } else {
                            Text(pages.settingsSections_unavailable).letters().foregroundStyle(Tint.muted)
                        }
                    }
                    .padding(16)
                }
                .scrollDismissesKeyboard(.interactively)
            }
        }
    }

    /// What is done from the top of a section.
    @ViewBuilder
    private var action: some View {
        if section == .avisos {
            PillButton(text: testing ? pages.notices_testing : pages.notices_test, height: 44, action: test)
                .disabled(testing || graph.team.link != .online)
                .accessibilityIdentifier("testNotices")
        } else if section == .bots && !graph.team.watches {
            AddButton(label: words.form_newAgent) { way.go(.newBot) }.accessibilityIdentifier("addBot")
        }
    }

    private func test() {
        testing = true
        Task {
            let (found, reason): ([Trial]?, String) = await graph.answered(
                .testNotices(language: graph.choices.language), "trials")
            trials = found ?? []
            untried = reason
            testing = false
        }
    }

    @ViewBuilder
    private func parts(_ who: Who) -> some View {
        switch section {
        case .perfil: ProfilePart(graph: graph)
        case .aparencia:
            AppearancePart(graph: graph)
            ConversationCards(graph: graph)
            web(who)
        case .avisos:
            NoticesPart(graph: graph, trials: trials, untried: untried)
            web(who)
        case .sugestoes: OfferPart(graph: graph)
        case .dispositivos:
            fromServer { settings, change in
                DevicesCard(graph: graph, devices: settings.sessions, change: change)
            }
            DevicesPart(graph: graph)
            LoginsRecord(graph: graph)
            if !who.owns { ServersCard(graph: graph) }
            web(who)
            LeaveCard(graph: graph)
        case .servidor:
            if who.owns {
                fromServer { settings, change in
                    ServerPart(graph: graph, way: way, settings: settings, change: change)
                }
            } else {
                ServerHead(graph: graph)
            }
            reached(who)
            web(who)
        case .provedores:
            page("uso", words.apps["uso"] ?? "")
            if who.owns {
                page("limites", pages.limits_title)
                fromServer { settings, change in
                    VStack(alignment: .leading, spacing: 14) {
                        AccountsCard(graph: graph, settings: settings, change: change)
                        SpendingLimitCard(graph: graph, settings: settings, change: change)
                        TightCard(graph: graph, settings: settings, change: change)
                    }
                }
            }
            web(who)
        case .bots:
            LazyVStack(alignment: .leading, spacing: 10) { BotCards(graph: graph, way: way) }
            if who.owns { PaceCards(graph: graph) }
            web(who)
        case .pessoas: EmptyView()
        case .permissoes:
            PermissionsPart(graph: graph)
            web(who)
        case .dados:
            if !who.owns && who.participates { LeavingCard(graph: graph) }
            safes(who)
            web(who)
        }
    }

    /// Where it is reached from, the other servers, the backup kept elsewhere and what was reported.
    @ViewBuilder
    private func reached(_ who: Who) -> some View {
        if SettingsCard.lugar.shows(who) { WhereReachedCard(graph: graph) }
        if who.owns { ServersCard(graph: graph) }
        if SettingsCard.fora.shows(who) { OutsideCard(graph: graph) }
        if SettingsCard.denuncias.shows(who) { ReportsCard(graph: graph) }
    }

    /// The personal data, the passwords, the folder of notes and the keys.
    @ViewBuilder
    private func safes(_ who: Who) -> some View {
        if SettingsCard.dados.shows(who) {
            FromServer(graph: graph, answers: KeptForBots.self, command: .keptForPages(), field: "kept") {
                kept, change in
                VStack(alignment: .leading, spacing: 14) {
                    DataCard(graph: graph, kept: kept) { change([]) }
                    PasswordsCard(graph: graph, kept: kept, change: change)
                }
            }
        }
        if SettingsCard.notas.shows(who) { NotesCard(graph: graph) }
        if SettingsCard.cofre.shows(who) {
            fromServer { settings, change in
                VaultCard(graph: graph, secrets: settings.secrets) { change([]) }
            }
        }
    }

    private func fromServer<Content: View>(
        @ViewBuilder _ content: @escaping (ServerSettings, @escaping @MainActor ([Command]) -> Void) -> Content
    ) -> some View {
        FromServer(
            graph: graph, answers: ServerSettings.self, command: .settings(), field: "settings", content: content)
    }

    private func page(_ key: String, _ name: String) -> some View {
        PillButton(text: name, wide: true) { way.go(.page(key)) }
            .accessibilityIdentifier("page-\(key)")
    }

    private func web(_ who: Who) -> some View {
        WebCards(graph: graph, section: section, who: who)
    }
}

/// The cards of a section that only the web has.
struct WebCards: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    @Environment(\.openURL) var open
    let graph: Graph
    let section: SettingsSection
    let who: Who

    var body: some View {
        let cards = SettingsCard.allCases.filter { !$0.native && $0.section(who) == section && $0.shows(who) }
        if !cards.isEmpty {
            Note(words.app_opensBrowser)
            Card(spacing: 0) {
                ForEach(cards, id: \.self) { card in
                    let drawn = drawing(of: card)
                    SettingsRow(title: title(of: card, pages), note: note(card)) {
                        Icon(art: drawn.art, ink: tone(drawn.tone), size: 28, lit: true)
                    } action: {
                        if let url = graph.web(card.address(who)) { open(url) }
                    }
                    .accessibilityHint(words.app_opensBrowser)
                    .accessibilityIdentifier("web-\(card.rawValue)")
                }
            }
        }
    }

    /// The sentence a card already has about what is in it.
    private func note(_ card: SettingsCard) -> String {
        switch card {
        case .lugar: pages.places_note
        default: ""
        }
    }
}

extension Graph {
    /// A place of the web of this server.
    func web(_ address: String) -> URL? {
        session.flatMap { URL(string: "\($0.server.origin)/\(address)") }
    }

    /// The language as the server and the web name it.
    var webLanguage: String { choices.language.hasPrefix("pt") ? "pt-BR" : "en" }

    /// What the person calls this server.
    var serverName: String {
        team.workspace?.serverName ?? session?.server.label ?? ""
    }
}

/// How a conversation looks, which follows what is chosen below at once.
private struct AppearancePart: View {
    @Environment(\.dynamicTypeSize) var letters
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let graph: Graph

    var body: some View {
        sample
        Card {
            Named(words.settingsPage_groups["tema"] ?? "")
            Segmented(
                name: words.settingsPage_groups["tema"] ?? "",
                options: words.themes.pairs.map { (value: $0.key, text: $0.value) }, chosen: graph.choices.theme,
                even: true
            ) { graph.choices.theme = $0 }
            if graph.team.background != nil {
                Divider()
                BackgroundLine(graph: graph)
            }
            Divider()
            language
        }
    }

    private var language: some View {
        let large = letters.isAccessibilitySize
        let layout =
            large ? AnyLayout(VStackLayout(alignment: .leading, spacing: 8)) : AnyLayout(HStackLayout(spacing: 12))
        return layout {
            VStack(alignment: .leading, spacing: 2) {
                Named(words.settingsPage_groups["idioma"] ?? "")
                Note(pages.settingsPage_languageNote)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            Pick(
                name: words.settingsPage_groups["idioma"] ?? "",
                options: [(value: "pt-BR", text: words.app_portuguese), (value: "en", text: words.app_english)],
                chosen: graph.webLanguage
            ) { graph.choices.chosenLanguage = $0 }
            .frame(maxWidth: large ? .infinity : 160)
        }
    }

    private var sample: some View {
        VStack(alignment: .leading, spacing: 8) {
            bubble(pages.settingsSections_sampleAsk, fill: Tint.strong, ink: Tint.onStrong)
                .frame(maxWidth: .infinity, alignment: .trailing)
            HStack(alignment: .bottom, spacing: 8) {
                if let bot = graph.team.bots.first { BotFace(shape: bot.shape, tone: tone(bot.color), size: 32) }
                bubble(pages.settingsSections_sampleAnswer, fill: Tint.panel, ink: Tint.ink)
            }
        }
        .padding(14)
        .boxed(radius: 22, fill: Tint.window)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(pages.settingsSections_sample)
    }

    private func bubble(_ text: String, fill: Color, ink: Color) -> some View {
        Text(text)
            .letters()
            .foregroundStyle(ink)
            .padding(.horizontal, 14)
            .padding(.vertical, 8)
            .background(fill, in: RoundedRectangle(cornerRadius: 18))
    }
}

/// This device: the server it is in, its lock and its version.
private struct DevicesPart: View {
    @Environment(\.words) var words
    let graph: Graph
    @State var lockMissing = false

    var body: some View {
        ServerNameLine(graph: graph)
        Card {
            Title(words.app_lockTitle, size: Letters.s16)
            if lockMissing { Failure(text: words.app_lockMissing) }
            SwitchLine(
                label: words.app_lock,
                on: Binding(
                    get: { graph.choices.lock },
                    set: { on in
                        lockMissing = on && !canLock()
                        if !lockMissing { graph.choices.lock = on }
                    }))
            Text(words.app_lockNote).letters(Letters.s13).foregroundStyle(Tint.muted)
        }
        VersionSection(graph: graph)
    }
}

/// The server by its name, and never by its address.
private struct ServerNameLine: View {
    @Environment(\.words) var words
    let graph: Graph

    var body: some View {
        Card {
            Title(words.app_server, size: Letters.s16)
            Text(graph.session?.server.label ?? "").letters()
            if let email = Keeper.Safe().signed()?.email {
                Text(email).letters(Letters.s13).foregroundStyle(Tint.muted)
                    .accessibilityLabel(words.app_account_named(email))
            }
        }
    }
}

private struct LeaveCard: View {
    @Environment(\.words) var words
    let graph: Graph
    @State var leaving = false

    var body: some View {
        if leaving {
            Card(edge: Tint.red) {
                Title(words.app_leaveTitle, size: Letters.s16)
                Text(words.app_account_leaveText).letters().foregroundStyle(Tint.muted)
                PillButton(text: words.app_leave, fill: .strong, wide: true) { graph.leave() }
                    .accessibilityIdentifier("leaveNow")
                PillButton(text: words.cancel, wide: true) { leaving = false }
            }
        } else {
            PillButton(text: words.app_leave, wide: true) { leaving = true }
                .accessibilityIdentifier("leave")
        }
    }
}
