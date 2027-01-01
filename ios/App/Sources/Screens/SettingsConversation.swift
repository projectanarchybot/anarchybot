// What the owner chooses about the conversations: the cards of links.
import AnarchyShared
import SwiftUI

struct ConversationCards: View {
    @Environment(\.pages) private var pages
    let graph: Graph

    var body: some View {
        FromServer(graph: graph, answers: ServerSettings.self, command: .settings(), field: "settings") {
            settings, change in
            Card {
                Title(pages.settingsSections_conversation, size: Letters.s16)
                SwitchLine(
                    label: pages.conversing_cards,
                    on: Binding(get: { settings.linkCards }, set: { change([.setLinkCards($0)]) }),
                    help: pages.conversing_cardsNote)
            }
        }
    }
}
