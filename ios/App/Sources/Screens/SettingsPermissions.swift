// What the person lets the bots do (web/src/settings/sections/Permissoes.svelte): their rules, what goes
// without asking, how long a request waits and what the bots did.
import AnarchyShared
import SwiftUI

/// The longest a rule may be.
private let ruleMost = 300

struct PermissionsPart: View {
    let graph: Graph

    var body: some View {
        RulesCard(graph: graph)
        if SettingsCard.confianca.shows(graph.team.who) {
            StandingCard(graph: graph)
            WaitCard(graph: graph)
        }
        DeedsCard(graph: graph, id: nil)
    }
}

private struct RulesCard: View {
    @Environment(\.pages) private var pages
    let graph: Graph
    @State var written = ""

    var body: some View {
        FromServer(graph: graph, answers: [Rule].self, command: .rules(), field: "rules") { rules, change in
            let takesPart = graph.team.who.participates
            TitledCard(art: Icons.hand, tone: "orange", title: pages.rules_title) {
                Note(pages.rules_help)
                ForEach(rules) { rule in
                    HStack(spacing: 8) {
                        Text(rule.text).letters().frame(maxWidth: .infinity, alignment: .leading)
                        if takesPart {
                            IconButton(art: Icons.x, label: pages.rules_remove(rule.text), size: 44, drawn: 16) {
                                change([.removeRule(rule.id)])
                            }
                        }
                    }
                    .frame(minHeight: 44)
                }
                if takesPart {
                    // The example is drawn inside the field: said with its name, or it shows and nothing reads it.
                    let asks = "\(pages.rules_title): \(pages.rules_placeholder)"
                    PillField(hint: pages.rules_placeholder, asks: asks, text: $written)
                        .accessibilityIdentifier("ruleText")
                    PillButton(text: pages.rules_add, wide: true) {
                        change([.addRule(String(text.prefix(ruleMost)))])
                    }
                    .disabled(text.isEmpty)
                    .accessibilityIdentifier("addRule")
                }
            }
            // Emptied once the server has it: what was refused stays to be sent again.
            .onChange(of: rules) { _, now in
                if now.contains(where: { $0.text == String(text.prefix(ruleMost)) }) { written = "" }
            }
        }
    }

    private var text: String { written.trimmingCharacters(in: .whitespacesAndNewlines) }
}

/// All that goes without asking, each to be taken back.
private struct StandingCard: View {
    @Environment(\.words) private var words
    @Environment(\.pages) private var pages
    let graph: Graph

    var body: some View {
        FromServer(graph: graph, answers: StandingLeaves.self, command: .standing(), field: "standing") {
            standing, change in
            TitledCard(art: Icons.shield, tone: "green", title: pages.standing_title) {
                Note(pages.standing_note)
                if standing.leaves.isEmpty { Note(pages.standing_none) }
                ForEach(standing.leaves) { leave in
                    row(leave) { change([.takeBack(leave.key)]) }
                }
                if standing.leaves.count > 1 {
                    PillButton(text: pages.standing_takeBackAll, fill: .quiet, wide: true) { change([.takeBack(nil)]) }
                }
            }
        }
    }

    private func row(_ leave: Leave, takeBack: @escaping () -> Void) -> some View {
        let bot = graph.team.agent(leave.agentId)
        let what = leave.said(words, pages)
        let since = leave.since.map {
            pages.standing_since(words.shortDay(Date(timeIntervalSince1970: Double($0) / 1000)))
        }
        let uses = leave.uses.map { pages.standing_uses($0) }
        let about = leave.uses == 0 ? pages.standing_uses(0) : [since, uses].compactMap { $0 }.joined(separator: ", ")
        return HStack(spacing: 10) {
            Faced(bot: bot, size: 36) {
                Text(what).letters(Letters.s15, .semibold)
                Note([bot.name, about].filter { !$0.isEmpty }.joined(separator: " · "))
            }
            .accessibilityElement(children: .combine)
            PillButton(text: pages.standing_takeBack, height: 44, action: takeBack)
                .accessibilityLabel(pages.standing_takeBackOf(what))
        }
    }
}

/// How long a request waits, and the e-mail about one that waits long.
private struct WaitCard: View {
    @Environment(\.pages) private var pages
    let graph: Graph

    var body: some View {
        FromServer(graph: graph, answers: RequestWaits.self, command: .requestWaits(), field: "requestWaits") {
            waits, change in
            Card {
                Named(pages.standing_wait)
                Pick(
                    name: pages.standing_wait,
                    options: waitsOffered(with: waits.lasts).map {
                        (value: String($0), text: waitSaid($0, pages))
                    },
                    chosen: String(waits.lasts)
                ) { chosen in
                    if let lasts = Int64(chosen) { change([.setRequestWaits(lasts: lasts, mail: waits.mail)]) }
                }
                SwitchLine(
                    label: pages.standing_mail,
                    on: Binding(
                        get: { waits.mail },
                        set: { change([.setRequestWaits(lasts: waits.lasts, mail: $0)]) }),
                    help: help(waits)
                )
                .disabled(!waits.mailAccount && !waits.mail)
            }
        }
    }

    /// The e-mail goes half way through a short wait, so that it still finds the request open.
    private func help(_ waits: RequestWaits) -> String {
        if !waits.mailAccount { return pages.standing_noMail }
        return waits.lasts < 2 * 3_600_000 ? pages.standing_afterHalf : pages.standing_afterHour
    }
}
