// What a bot does without asking and how far it goes (web/src/agents/TrustCards.svelte and
// SpendingTools.svelte). Each choice is kept at once: it is not of the profile.
import AnarchyShared
import SwiftUI

/// A card with a drawing beside its title, as those of the page of a bot, and what acts on it after them.
struct TitledCard<After: View, Content: View>: View {
    let art: Art
    let tone: String
    let title: String
    @ViewBuilder let after: After
    @ViewBuilder let content: Content

    var body: some View {
        Card {
            HStack(spacing: 12) {
                Tile(art: art, tone: tone)
                Title(title, size: Letters.s16).frame(maxWidth: .infinity, alignment: .leading)
                after
            }
            content
        }
    }
}

extension TitledCard where After == EmptyView {
    init(art: Art, tone: String, title: String, @ViewBuilder content: () -> Content) {
        self.init(art: art, tone: tone, title: title, after: { EmptyView() }, content: content)
    }
}

extension Graph {
    /// Sends what was just turned, asks again, and gives why it was not taken, or nothing.
    func turned<Answer>(_ command: Command, asking: Question<Answer>) async -> String? {
        guard let session else { return nil }
        let reason = await session.refusal(command)
        await session.read(asking)
        return reason
    }
}

private struct Area {
    let key: String
    let art: Art
    let tone: String
    let name: String
    let help: String
}

struct TrustCards: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let graph: Graph
    let id: String
    let autonomy: String
    /// The connected apps the bot uses.
    let connectors: [String]
    /// Whether it opens pages at all.
    let browses: Bool
    /// What was just turned and the server has not said yet.
    @State var sent: Trust?
    @State var failed = ""

    private var told: Trust? { graph.team.answer(Questions.trust(id)) }

    var body: some View {
        VStack(spacing: 16) {
            if let trust = sent ?? told {
                card(trust)
                let used = (graph.team.answer(Questions.serverSettings)?.connectors ?? [])
                    .filter { connectors.contains($0.id) }
                if browses || !used.isEmpty {
                    ReachCard(graph: graph, id: id, trust: trust, used: used, browses: browses, save: save)
                }
            }
        }
        .task(id: graph.team.link == .online) {
            graph.tell {
                $0.read(Questions.trust(id))
                $0.read(Questions.serverSettings)
            }
        }
        // Another revision: something of the bot was changed somewhere else.
        .task(id: graph.team.workspace?.agents) { graph.tell { $0.read(Questions.payAlone(id)) } }
        .onChange(of: told) { sent = nil }
    }

    private func card(_ trust: Trust) -> some View {
        let areas = [
            Area(
                key: "calendar", art: Icons.calendar, tone: "red", name: pages.trust_areas_calendar,
                help: pages.trust_areaHelp_calendar),
            Area(
                key: "mail", art: Icons.mail, tone: "blue", name: pages.trust_areas_mail,
                help: pages.trust_areaHelp_mail),
            Area(
                key: "messages", art: Icons.messageCircle, tone: "green", name: pages.trust_areas_messages,
                help: pages.trust_areaHelp_messages),
            Area(
                key: "purchases", art: Icons.shoppingBasket, tone: "orange", name: pages.trust_areas_purchases,
                help: pages.trust_areaHelp_purchases),
            Area(
                key: "files", art: Icons.fileText, tone: "violet", name: pages.trust_areas_files,
                help: pages.trust_areaHelp_files),
        ]
        let levels = [
            (value: "looks", text: pages.trust_levels_looks), (value: "prepares", text: pages.trust_levels_prepares),
            (value: "does", text: pages.trust_levels_does),
        ]
        return TitledCard(art: Icons.shield, tone: "blue", title: pages.trust_title) {
            Note(pages.trust_note)
            Failure(text: failed)
            ForEach(areas, id: \.key) { area in
                VStack(alignment: .leading, spacing: 10) {
                    HStack(spacing: 12) {
                        Tile(art: area.art, tone: area.tone)
                        VStack(alignment: .leading, spacing: 2) {
                            Text(area.name).letters(Letters.s15, .semibold)
                            Note(area.help)
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                    }
                    .accessibilityElement(children: .combine)
                    Segmented(
                        name: area.name, options: levels,
                        chosen: trust.areas[area.key] ?? usualLevel(autonomy, area.key)
                    ) {
                        var next = trust
                        next.areas[area.key] = $0
                        save(next)
                    }
                    .accessibilityIdentifier("trust-\(area.key)")
                }
            }
            Divider()
            HStack(spacing: 10) {
                Icon(art: Icons.hand, ink: Tint.muted, size: 18)
                Note((graph.team.answer(Questions.payAlone(id)) ?? PayAlone()).said(words, pages))
            }
            .accessibilityElement(children: .combine)
            // Only a bot that asks sometimes or goes ahead is let do anything alone.
            if autonomy != "ask" && autonomy != "act" { Note(pages.trust_stillAsks) }
        }
    }

    private func save(_ next: Trust) {
        sent = next
        failed = ""
        Task {
            if let reason = await graph.turned(.setTrust(id, next), asking: Questions.trust(id)) {
                failed = words.refused(reason)
                sent = nil
            }
        }
    }
}

/// The only sites it may open and how far it goes in each app.
private struct ReachCard: View {
    @Environment(\.pages) var pages
    let graph: Graph
    let id: String
    let trust: Trust
    let used: [LinkedApp]
    let browses: Bool
    let save: (Trust) -> Void
    /// What was typed and not yet sent.
    @State var typed: String?
    @FocusState var writing: Bool

    var body: some View {
        let reaches = [
            (value: "reads", text: pages.trust_reach_reads), (value: "changes", text: pages.trust_reach_changes),
            (value: "all", text: pages.trust_reach_all),
        ]
        Card {
            Title(pages.trust_reachTitle, size: Letters.s16)
            if browses {
                Named(pages.trust_sites)
                PillField(
                    hint: pages.trust_sites,
                    text: Binding(
                        get: { typed ?? trust.sites?.joined(separator: "\n") ?? "" }, set: { typed = $0 }),
                    lines: 4, keyboard: .URL
                )
                .focused($writing)
                .accessibilityIdentifier("trustSites")
                Note(pages.trust_sitesHelp)
            }
            ForEach(used) { app in
                Named(app.name)
                Segmented(name: app.name, options: reaches, chosen: trust.apps[app.id] ?? "all") {
                    var next = trust
                    next.apps[app.id] = $0
                    save(next)
                }
                SpendingTools(graph: graph, id: id, connector: app.id, marked: trust.spends?[app.id] ?? [:]) {
                    tool, on in
                    var next = trust
                    var spends = next.spends ?? [:]
                    spends[app.id, default: [:]][tool] = on
                    next.spends = spends
                    save(next)
                }
            }
            if !used.isEmpty { Note(pages.trust_reachHelp) }
        }
        // Sent when the person leaves the field, or the page.
        .onChange(of: writing) { if !writing { send() } }
        .onDisappear(perform: send)
    }

    private func send() {
        guard let written = typed else { return }
        typed = nil
        var next = trust
        next.sites = sites(in: written)
        save(next)
    }
}

/// Which tools of one app spend credits: asked before each use, below the level that goes ahead.
private struct SpendingTools: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let graph: Graph
    let id: String
    let connector: String
    /// What the person marked; the rest is as the app and the name of the tool say.
    let marked: [String: Bool]
    let mark: (String, Bool) -> Void
    @State var open = false
    @State var tools: [AppTool]?
    @State var failed = ""

    var body: some View {
        PillButton(text: pages.trust_spending, fill: .quiet, height: 44) { open.toggle() }
            .task(id: open) { if open { await ask() } }
        if open {
            Failure(text: failed)
            if let tools {
                Note(tools.isEmpty ? pages.trust_noTools : pages.trust_spendingHelp)
                ForEach(tools) { tool in
                    SwitchLine(
                        label: tool.name,
                        on: Binding(get: { marked[tool.name] ?? tool.spends }, set: { mark(tool.name, $0) }))
                }
            } else if failed.isEmpty {
                ProgressView().frame(maxWidth: .infinity, minHeight: 48)
            }
        }
    }

    private func ask() async {
        guard let session = graph.session else { return }
        failed = ""
        let (found, reason): ([AppTool]?, String?) = await session.told(
            .appTools(id, connectorId: connector), "appTools")
        tools = found ?? tools
        failed = words.refused(reason)
    }
}
