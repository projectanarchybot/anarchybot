// From where this server is reached and the other servers of the person (web/src/anywhere/AnywhereCard.svelte and
// ServersCard.svelte), and the answers people reported (web/src/settings/ReportsCard.svelte).
import AnarchyShared
import SwiftUI

/// A line that opens the web for what is done there.
struct WebLine: View {
    @Environment(\.words) private var words
    @Environment(\.openURL) private var open
    let graph: Graph
    let title: String
    let address: String

    var body: some View {
        SettingsRow(title: title, note: words.app_opensBrowser) {
            if let url = graph.web(address) { open(url) }
        }
    }
}

struct WhereReachedCard: View {
    @Environment(\.pages) private var pages
    let graph: Graph

    var body: some View {
        FromServer(graph: graph, answers: ReachPlaces.self, command: .places(), field: "places") { places, _ in
            let drawn = drawing(of: .lugar)
            TitledCard(art: drawn.art, tone: drawn.tone, title: title(of: .lugar, pages)) {
                if let account = places.account {
                    DetailRow(title: graph.serverName, detail: said(account)) {
                        Tile(art: account.strange ? Icons.warning : Icons.server, tone: "orange")
                    } end: {
                        if account.name != nil && !account.strange {
                            let stopped = account.trouble != nil
                            Tag(
                                stopped ? pages.places_stopped : pages.places_on,
                                dot: stopped ? Tint.orange : Tint.green)
                        }
                    }
                    if account.strange { Failure(text: pages.places_strangeNote(graph.serverName)) }
                    if account.name != nil { Note(pages.places_useElsewhere) }
                    WebLine(
                        graph: graph, title: account.name == nil ? pages.places_enter : pages.places_leave,
                        address: SettingsCard.lugar.address(graph.team.who))
                } else {
                    // With no service of accounts, only the computer of the server.
                    DetailRow(title: graph.serverName, detail: "") {
                        Tile(art: Icons.monitor, tone: "green")
                    } end: {
                        Tag(pages.places_on, dot: Tint.green)
                    }
                }
            }
        }
    }

    private func said(_ account: AccountReach) -> String {
        if account.strange { return pages.places_strange(graph.serverName) }
        if account.name == nil { return pages.places_enterNote }
        return account.preparing ? pages.places_preparing : account.account ?? ""
    }
}

struct ServersCard: View {
    @Environment(\.words) private var words
    @Environment(\.pages) private var pages
    @Environment(\.openURL) private var open
    let graph: Graph
    @State var account: OtherServers?
    @State var renaming: NamedServer?

    var body: some View {
        FromServer(graph: graph, answers: [NamedServer].self, command: .keptServers(), field: "keptServers") {
            kept, change in
            card(kept, change)
                .sheet(item: $renaming) { server in
                    NameSheet(title: words.folders_rename, name: server.name) { name in
                        change([.keepServer(NamedServer(id: server.id, name: name, address: server.address))])
                    }
                }
        }
        // Only who owns the server is told which others the account has.
        .task(id: graph.team.link == .online) {
            guard graph.team.owns else { return }
            let (found, _): (OtherServers?, String) = await graph.answered(.accountServers(), "servers")
            account = found ?? account
        }
    }

    private func card(_ kept: [NamedServer], _ change: @escaping @MainActor ([Command]) -> Void) -> some View {
        let drawn = drawing(of: .servidores)
        let here = hereAmong(kept, origin: graph.session?.server.origin ?? "")
        let listed = account?.servers ?? []
        // One the account already lists is not shown twice.
        let others = kept.filter { one in
            one.id != here?.id && !listed.contains { hereAmong([one], origin: $0.address) != nil }
        }
        return TitledCard(art: drawn.art, tone: drawn.tone, title: title(of: .servidores, pages)) {
            DetailRow(title: here?.name ?? graph.serverName, detail: pages.servers_here) {
                Tile(art: Icons.server, tone: "orange")
            } end: {
                if let here { menu(here, change) }
            }
            ForEach(listed) { server in
                DetailRow(title: server.label, detail: told(server)) {
                    Tile(art: Icons.server, tone: "orange")
                } end: {
                    if server.online { openButton(server.address, server.label) }
                }
            }
            ForEach(others) { server in
                DetailRow(title: server.name, detail: "") {
                    Tile(art: Icons.server, tone: "orange")
                } end: {
                    HStack(spacing: 4) {
                        openButton(server.address, server.name)
                        menu(server, change)
                    }
                }
            }
            if !others.isEmpty || !listed.isEmpty { Note(pages.servers_apart) }
            if graph.team.owns && account?.listed == true {
                let address = SettingsCard.servidores.address(graph.team.who)
                WebLine(graph: graph, title: pages.servers_add, address: address)
                WebLine(graph: graph, title: pages.servers_move, address: address)
            } else {
                Note(pages.servers_ofAccount)
            }
        }
    }

    private func menu(_ server: NamedServer, _ change: @escaping @MainActor ([Command]) -> Void) -> some View {
        ServerMenu(
            name: server.name, label: pages.servers_options(server.name),
            choices: [
                Choice(name: words.folders_rename) { renaming = server },
                Choice(name: words.remove, danger: true) { change([.forgetServer(server.id)]) },
            ])
    }

    private func openButton(_ address: String, _ name: String) -> some View {
        PillButton(text: pages.servers_open, height: 44) {
            if let url = URL(string: address) { open(url) }
        }
        .accessibilityLabel("\(pages.servers_open): \(name)")
    }

    private func told(_ server: OtherServer) -> String {
        if !server.online { return pages.servers_awaySince(words.writtenAt(server.seenAt)) }
        return server.version.map { pages.servers_version($0) } ?? ""
    }
}

private struct ServerMenu: View {
    let name: String
    let label: String
    let choices: [Choice]
    @State var open = false

    var body: some View {
        IconButton(art: Icons.ellipsis, label: label, size: 44) { open = true }
            .sheet(isPresented: $open) { ChoiceSheet(title: name, choices: choices) }
    }
}

/// Nothing is shown while there is none.
struct ReportsCard: View {
    @Environment(\.pages) private var pages
    @Environment(\.words) private var words
    let graph: Graph

    var body: some View {
        FromServer(
            graph: graph, answers: [ReportedAnswer].self, command: .answerReports(), field: "answerReports"
        ) { reports, change in
            if !reports.isEmpty {
                let drawn = drawing(of: .denuncias)
                TitledCard(art: drawn.art, tone: drawn.tone, title: title(of: .denuncias, pages)) {
                    LazyVStack(alignment: .leading, spacing: 16) {
                        ForEach(reports) { one in
                            report(one) { change([.closeAnswerReport(one.id)]) }
                        }
                    }
                }
            }
        }
    }

    private func report(_ one: ReportedAnswer, close: @escaping () -> Void) -> some View {
        let headline = pages.report_from(one.bot, one.by.isEmpty ? pages.report_owner : one.by)
        let reason = pages.report_reasons[one.reason] ?? one.reason
        let day = words.writtenAt(one.at)
        // What is copied to be sent on by hand: nothing of it leaves the server by itself.
        let written = [headline, "\(reason). \(one.note)".trimmingCharacters(in: .whitespaces), one.text]
            .joined(separator: "\n\n")
        return VStack(alignment: .leading, spacing: 8) {
            Text(headline).letters(Letters.s15, .medium)
            Note(one.note.isEmpty ? "\(day) · \(reason)" : "\(day) · \(reason): \(one.note)")
            Text(one.text).letters(Letters.s13).lineLimit(8)
                .padding(.horizontal, 16)
                .padding(.vertical, 12)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(Tint.field, in: RoundedRectangle(cornerRadius: 16))
            Flow(spacing: 8) {
                PillButton(text: pages.report_copy, height: 44) { copyHere(written) }
                PillButton(text: pages.report_done, height: 44, action: close)
            }
        }
    }
}
