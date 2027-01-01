// What is offered ready once an account is linked (web/src/linking/LinkedOffers.svelte). Nothing is made
// before the person says, and of which bot.
import AnarchyShared
import SwiftUI

extension TeamState {
    /// Whether there is anything to offer to: who takes part, and a bot to do it.
    var offers: Bool { !watches && !bots.isEmpty }
}

struct LinkedOffers: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let graph: Graph
    let mail: Bool
    let done: () -> Void
    /// Made once, so that pressing again changes the same ones.
    @State private var ids = [newId(), newId(), newId()]
    /// The places of those switched on: the first starts on.
    @State private var on: Set<Int> = [0]
    @State private var bot = ""

    var body: some View {
        let offers = linkedOffers(mail: mail, words, pages)
        let app = mail ? "email" : "agenda"
        VStack(spacing: 0) {
            Header(title: words.apps[app] ?? "", back: done)
            ScrollView {
                VStack(alignment: .leading, spacing: 12) {
                    if let look = appLooks[app] { Icon(art: look.icon, ink: tone(look.color), size: 64, lit: true) }
                    Title(mail ? pages.linking_offers_mailTitle : pages.linking_offers_calendarTitle, size: Letters.s22)
                    Text(pages.linking_offers_question).letters().foregroundStyle(Tint.muted)
                    ForEach(Array(offers.enumerated()), id: \.offset) { at, offer in card(at, offer) }
                    Named(pages.routinesPage_who)
                    BotPick(team: graph.team, name: pages.routinesPage_who, chosen: $bot)
                }
                .padding(16)
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            VStack(spacing: 8) {
                Submit(text: pages.linking_offers_start) { start(offers) }
                    .disabled(bot.isEmpty && !on.isEmpty)
                PillButton(text: pages.linking_offers_later, fill: .quiet, wide: true, action: done)
            }
            .padding(.horizontal, 16)
            .padding(.vertical, 8)
        }
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier("offers")
    }

    private func card(_ at: Int, _ offer: LinkedOffer) -> some View {
        Card(edge: on.contains(at) ? Tint.blue : Tint.line) {
            HStack(spacing: 12) {
                BotFace(shape: "clover", tone: tone(offer.color), size: 40)
                SwitchLine(
                    label: offer.name,
                    on: Binding(
                        get: { on.contains(at) },
                        set: { if $0 { on.insert(at) } else { on.remove(at) } }), help: offer.moment)
            }
        }
    }

    private func start(_ offers: [LinkedOffer]) {
        let zone = TimeZone.current.identifier
        let chosen = on.sorted().filter(offers.indices.contains).map { offers[$0].command(ids[$0], bot, zone) }
        graph.tell { session in for command in chosen { session.write(command) } }
        done()
    }
}
