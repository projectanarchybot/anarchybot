// The backup kept on another computer too (web/src/settings/CopiesCard.svelte and CopyServerDialog.svelte). To a
// server of the account it is chosen here, by name; a service of storage is set up on the web.
import AnarchyShared
import SwiftUI

private struct KeyShown: Identifiable {
    let key: String
    var id: String { key }
}

struct OutsideCard: View {
    @Environment(\.pages) private var pages
    @Environment(\.words) private var words
    let graph: Graph
    @State var choosing = false
    @State private var shown: KeyShown?
    @State var failed = ""

    var body: some View {
        FromServer(graph: graph, answers: OutsideCopies.self, command: .copies(), field: "care") { copies, change in
            let drawn = drawing(of: .fora)
            TitledCard(art: drawn.art, tone: drawn.tone, title: title(of: .fora, pages)) {
                Note(pages.elsewhere_about)
                SwitchLine(
                    label: pages.elsewhere_also,
                    on: Binding(
                        get: { copies.sends },
                        set: { if $0 { choosing = true } else { change([.stopCopies()]) } }),
                    help: pages.elsewhere_locked
                )
                .accessibilityIdentifier("copyElsewhere")
                if copies.sends { status(copies) }
                if copies.sends && !copies.server.isEmpty {
                    Note(pages.elsewhere_goesTo(copies.server))
                    Flow(spacing: 8) {
                        PillButton(text: pages.servers_other, height: 44) { choosing = true }
                        PillButton(text: pages.elsewhere_showKey, height: 44) { show(kept: false) }
                    }
                }
                if copies.takes {
                    Note(copies.keeps.isEmpty ? pages.elsewhere_taking : pages.elsewhere_keepsOf(copies.keeps))
                    Flow(spacing: 8) {
                        if !copies.keeps.isEmpty {
                            PillButton(text: pages.elsewhere_showKey, height: 44) { show(kept: true) }
                        }
                        PillButton(text: pages.elsewhere_stopTaking, height: 44) { change([.stopTakingCopies()]) }
                    }
                }
                Failure(text: failed)
                WebLine(
                    graph: graph, title: pages.elsewhere_storage, address: SettingsCard.fora.address(graph.team.who))
            }
            .sheet(isPresented: $choosing) { CopyServerSheet(graph: graph) { change([]) } }
        }
        .sheet(item: $shown) { key in KeySheet(key: key.key) }
    }

    private func status(_ copies: OutsideCopies) -> some View {
        let sent = copies.sentAt.map { at in
            let date = Date(timeIntervalSince1970: Double(at) / 1000)
            return pages.elsewhere_last(words.shortDay(date), clock(at, locale: words.locale))
        }
        let said =
            copies.failed
            ? (title: pages.elsewhere_failed, detail: pages.elsewhere_triesAgain)
            : sent.map { (title: $0, detail: pages.elsewhere_size(words.fileSize(copies.sentBytes ?? 0))) }
                ?? (title: pages.elsewhere_sending, detail: pages.elsewhere_keeps)
        return DetailRow(title: said.title, detail: said.detail, wrong: copies.failed) {
            Icon(art: copies.failed ? Icons.x : Icons.check, ink: copies.failed ? Tint.redInk : Tint.green, size: 20)
        } end: {
            EmptyView()
        }
    }

    private func show(kept: Bool) {
        Task {
            let (found, reason): (ShownKey?, String) = await graph.answered(.showCopiesKey(kept: kept), "care")
            shown = found.map { KeyShown(key: $0.key) }
            failed = reason
        }
    }
}

private struct KeySheet: View {
    @Environment(\.pages) private var pages
    @Environment(\.words) private var words
    @Environment(\.dismiss) private var dismiss
    let key: String

    var body: some View {
        SheetBox(title: pages.elsewhere_lockKey) {
            Text(pages.elsewhere_keptBoth).letters()
            Text(key).letters(Letters.s13, mono: true).privacySensitive()
            PillButton(text: pages.people_copy, wide: true) { copyHere(key) }
            PillButton(text: words.close, fill: .quiet, wide: true) { dismiss() }
        }
        .veiled()
    }
}

/// Which of the servers of the account keeps the copies: by its name, and nothing is typed.
private struct CopyServerSheet: View {
    @Environment(\.pages) private var pages
    @Environment(\.words) private var words
    @Environment(\.dismiss) private var dismiss
    let graph: Graph
    let kept: () -> Void
    @State var servers: [OtherServer]?
    @State var chosen = ""
    /// The name that showed to be another computer than before.
    @State var another = ""
    @State var asked = false
    @State var failed = ""
    @State var sending = false

    private var label: String { servers?.first { $0.name == chosen }?.label ?? chosen }

    var body: some View {
        SheetBox(title: pages.elsewhere_title) {
            Failure(text: failed)
            if another == chosen && !chosen.isEmpty {
                PillButton(text: pages.elsewhere_confirmServer, height: 44) { asked = true }
            }
            if let servers {
                if servers.isEmpty {
                    Text(pages.servers_noneToMove).letters()
                } else {
                    Pick(
                        name: pages.elsewhere_server,
                        options: servers.map { (value: $0.name, text: $0.label) }, chosen: chosen
                    ) { chosen = $0 }
                }
            } else if failed.isEmpty {
                ProgressView().frame(maxWidth: .infinity, minHeight: 48)
            }
            if !chosen.isEmpty {
                Submit(text: words.form_save) { save(confirmed: false) }
                    .disabled(sending)
                    .accessibilityIdentifier("keep")
            }
            PillButton(text: words.cancel, fill: .quiet, wide: true) { dismiss() }
        }
        .task {
            let (found, reason): (OtherServers?, String) = await graph.answered(.accountServers(), "servers")
            servers = found?.servers
            chosen = (found?.servers.first { $0.online } ?? found?.servers.first)?.name ?? ""
            failed = reason
        }
        .sheet(isPresented: $asked) {
            Confirm(
                title: pages.elsewhere_confirmServer, text: pages.elsewhere_confirmServerText(label),
                confirm: pages.elsewhere_confirmServer
            ) { save(confirmed: true) }
        }
    }

    private func save(confirmed: Bool) {
        guard !sending, let session = graph.session else { return }
        sending = true
        failed = ""
        another = ""
        let server = chosen
        Task {
            let reason = await session.refusal(.copyToServer(server, confirmed: confirmed))
            sending = false
            guard let reason else {
                kept()
                return dismiss()
            }
            // What the person can do about it differs from what these words say elsewhere.
            switch reason {
            case "busy": failed = pages.elsewhere_busyThere
            case "invalid":
                failed = pages.elsewhere_notSame
                another = server
            default: failed = words.refused(reason)
            }
        }
    }
}
