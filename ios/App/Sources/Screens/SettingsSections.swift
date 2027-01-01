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

    var body: some View {
        let who = graph.team.who
        VStack(spacing: 0) {
            Header(title: pages.settingsSections_names[section.rawValue] ?? "")
            ScrollView {
                VStack(alignment: .leading, spacing: 14) {
                    Offline(graph: graph)
                    // A notice may have led here before the server said who this is.
                    if sections(of: who, [section]).isEmpty {
                        Text(pages.settingsSections_unavailable).letters().foregroundStyle(Tint.muted)
                    } else {
                        parts(who)
                    }
                }
                .padding(16)
            }
            .scrollDismissesKeyboard(.interactively)
        }
    }

    @ViewBuilder
    private func parts(_ who: Who) -> some View {
        switch section {
        case .perfil: ProfilePart(graph: graph)
        case .aparencia:
            AppearancePart(graph: graph)
            if who.owns { ConversationCards(graph: graph) }
            web(who)
        case .avisos:
            NoticesPart(graph: graph)
            web(who)
        case .sugestoes: OfferPart(graph: graph)
        case .dispositivos:
            fromServer { settings, change in
                DevicesCard(graph: graph, devices: settings.sessions, change: change)
            }
            DevicesPart(graph: graph)
            web(who)
            LeaveCard(graph: graph)
        case .servidor:
            if who.owns {
                fromServer { settings, change in
                    ServerCareCard(graph: graph, way: way, settings: settings, change: change)
                }
                ServerNameLine(graph: graph)
            } else {
                ServerHead(graph: graph)
            }
            web(who)
        case .provedores:
            page("uso", words.apps["uso"] ?? "")
            if who.owns {
                page("limites", pages.limits_title)
                fromServer { settings, change in
                    VStack(alignment: .leading, spacing: 14) {
                        AccountsCard(graph: graph, settings: settings, change: change)
                        SpendingLimitCard(graph: graph, settings: settings, change: change)
                    }
                }
            }
            web(who)
        case .bots:
            page("agentes", words.apps["agentes"] ?? "")
            web(who)
        case .pessoas: page("pessoas", pages.settingsPage_groups["pessoas"] ?? "")
        case .permissoes, .dados: web(who)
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
        case .modo: pages.mode_help
        case .cofre: pages.vault_note
        case .senhas: pages.sites_listNote
        case .dados: pages.sites_dataNote
        case .pessoas: who.manages ? pages.people_note : pages.divides_title
        case .lugar: pages.places_note
        case .regras: pages.rules_help
        case .jeito: pages.way_opensHelp
        case .confianca: pages.standing_note
        case .notas: pages.ties_notes_help
        case .sistema: pages.ties_tell_help
        default: ""
        }
    }
}

extension Graph {
    /// A place of the web of this server.
    func web(_ address: String) -> URL? {
        session.flatMap { URL(string: "\($0.server.origin)/\(address)") }
    }

    /// What the person calls this server.
    var serverName: String {
        team.workspace?.serverName ?? session?.server.label ?? ""
    }
}

/// How a conversation looks, which follows what is chosen below at once.
private struct AppearancePart: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let graph: Graph

    var body: some View {
        sample
        Card {
            Named(words.settingsPage_groups["tema"] ?? "")
            Segmented(
                name: words.settingsPage_groups["tema"] ?? "",
                options: words.themes.pairs.map { (value: $0.key, text: $0.value) }, chosen: graph.choices.theme
            ) { graph.choices.theme = $0 }
            BackgroundLine(graph: graph)
            Named(words.settingsPage_groups["idioma"] ?? "")
            Segmented(
                name: words.settingsPage_groups["idioma"] ?? "",
                options: [(value: "pt-BR", text: words.app_portuguese), (value: "en", text: words.app_english)],
                chosen: graph.choices.language.hasPrefix("pt") ? "pt-BR" : "en"
            ) { graph.choices.chosenLanguage = $0 }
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

private struct ServerHead: View {
    @Environment(\.words) var words
    let graph: Graph

    var body: some View {
        HStack(spacing: 12) {
            Icon(art: Icons.server, ink: Tint.orange, size: 40, lit: true)
            VStack(alignment: .leading, spacing: 2) {
                Text(graph.serverName).letters(Letters.s16, .semibold)
                if graph.team.link == .online { Note(words.app_account_on) }
            }
        }
        .accessibilityElement(children: .combine)
    }
}
