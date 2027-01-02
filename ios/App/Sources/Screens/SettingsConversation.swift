// How the bots are talked with: the voice of the server, the cards of links and the advanced mode
// (web/src/settings/sections/Aparencia.svelte and the cards under it).
import AnarchyShared
import SwiftUI

struct ConversationCards: View {
    @Environment(\.words) private var words
    @Environment(\.pages) private var pages
    let graph: Graph
    @State var managing = false

    private var voice: Bool { graph.team.workspace?.voice == "on" }

    var body: some View {
        if graph.team.owns {
            FromServer(graph: graph, answers: ServerSettings.self, command: .settings(), field: "settings") {
                settings, change in
                Card {
                    Title(pages.settingsSections_conversation, size: Letters.s16)
                    if voice {
                        DetailRow(title: pages.settingsPage_groups["voz"] ?? "", detail: pages.voice_readyShort) {
                            PillButton(text: pages.voice_manage, height: 44) { managing = true }
                                .accessibilityIdentifier("manageVoice")
                        }
                        Divider()
                    }
                    SwitchLine(
                        label: pages.conversing_cards,
                        on: Binding(get: { settings.linkCards }, set: { change([.setLinkCards($0)]) }),
                        help: pages.conversing_cardsShort)
                }
                .sheet(isPresented: $managing) {
                    SheetBox(title: pages.settingsPage_groups["voz"] ?? "") {
                        Text(words.voice_on).letters().foregroundStyle(Tint.muted)
                        PillButton(text: words.voice_remove, fill: .danger, wide: true) {
                            managing = false
                            change([.removeVoice()])
                        }
                        PillButton(text: words.close, fill: .quiet, wide: true) { managing = false }
                    }
                }
            }
        }
        ModeCard(graph: graph)
    }
}

private struct ModeCard: View {
    @Environment(\.pages) private var pages
    let graph: Graph
    @State var failed = ""

    var body: some View {
        Card {
            SwitchLine(
                label: pages.mode_title,
                on: Binding(
                    get: { graph.team.advanced },
                    set: { on in Task { failed = await graph.refused(.setMode(advanced: on)) } }),
                help: pages.mode_helpShort
            )
            .accessibilityIdentifier("advancedMode")
            .disabled(graph.team.link != .online)
            Failure(text: failed)
        }
    }
}
