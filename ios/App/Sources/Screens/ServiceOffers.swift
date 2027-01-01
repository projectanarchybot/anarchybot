// A bot offers to link a service, under the answer it did so in (web/src/shop/ServiceOfferCard.svelte).
// Nothing is linked without the person asking for it.
import AnarchyShared
import SwiftUI

struct ServiceOffers: View {
    let graph: Graph
    let conversationId: String?
    let messageId: String

    var body: some View {
        let offers = conversationId.flatMap { graph.team.conversations[$0] }?.serviceOffers ?? []
        ForEach(offers.filter { $0.messageId == messageId }, id: \.service) {
            OfferCard(graph: graph, conversationId: conversationId ?? "", offer: $0)
        }
    }
}

private struct OfferCard: View {
    @Environment(\.pages) var pages
    let graph: Graph
    let conversationId: String
    let offer: ServiceOffer
    @State private var data: ShopData?

    var body: some View {
        let services = data?.table.services.withList(graph.team.storeSettings?.store) ?? []
        VStack(alignment: .leading, spacing: 6) {
            if let service = services.first(where: { $0.key == offer.service }), let data {
                card(service, about: service.said(in: graph.choices.language, data.said).first ?? "")
                Aside(art: Icons.shield, text: pages.shop_goesOn)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .followingStore(graph, $data)
    }

    private func card(_ service: ListedService, about: String) -> some View {
        Card {
            HStack(spacing: 12) {
                ServiceMark(service: service, size: 44)
                VStack(alignment: .leading, spacing: 0) {
                    Text(service.name).letters(Letters.s15, .semibold)
                    Note(about)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            if !graph.team.watches {
                Flow {
                    PillButton(text: pages.shop_notNow, fill: .quiet, height: 44) { answer(false) }
                    PillButton(text: pages.shop_link, fill: .strong, height: 44) {
                        answer(true)
                        graph.linking.open(service.key)
                    }
                    .accessibilityLabel(pages.shop_offered(service.name))
                }
            }
        }
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier("serviceOffer")
    }

    private func answer(_ link: Bool) {
        let command = Command.answerServiceOffer(conversationId, messageId: offer.messageId, link: link)
        graph.tell { $0.write(command) }
    }
}
