// What one bot already made, the pinned ones first (web/src/live-pages/Made.svelte).
import AnarchyShared
import SwiftUI
import UIKit

struct MadeList: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let graph: Graph
    let way: Way
    let id: String
    @State var kind = "all"

    var body: some View {
        let made = graph.team.answer(Questions.madeBy(id))
        let pinned = Set(graph.team.arrangement.made)
        let shown = shownOf(made ?? [], kind: kind, pinned: pinned)
        VStack(alignment: .leading, spacing: 12) {
            Segmented(
                name: pages.livePages_made_label,
                options: [
                    (value: "all", text: pages.livePages_made_all), (value: "page", text: pages.livePages_made_page),
                    (value: "text", text: pages.livePages_made_text),
                    (value: "photo", text: pages.livePages_made_photo),
                ], chosen: kind
            ) { kind = $0 }
            if made != nil && shown.isEmpty { Note(pages.livePages_nothingMade) }
            ForEach(shown) { row($0, kept: pinned.contains($0.id)) }
        }
    }

    private func row(_ one: Made, kept: Bool) -> some View {
        let (art, tint, label): (Art, String, String) =
            switch one.kind {
            case "photo": (Icons.image, "green", pages.livePages_kinds_photo)
            case "text": (Icons.fileText, "yellow", pages.livePages_kinds_text)
            default: (Icons.globe, "blue", pages.livePages_kinds_page)
            }
        return HStack(spacing: 12) {
            Button {
                open(one)
            } label: {
                HStack(spacing: 12) {
                    Tile(art: art, tone: tint)
                    VStack(alignment: .leading, spacing: 2) {
                        Text(one.title).letters(Letters.s15, .semibold).lineLimit(1)
                        Note("\(label), \(words.since(one.at))")
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
                .frame(minHeight: 56)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            if !graph.team.watches {
                IconButton(
                    art: Icons.pin, label: kept ? pages.livePages_unpin(one.title) : pages.livePages_pin(one.title),
                    size: 44, ink: kept ? Tint.ink : Tint.muted
                ) { graph.tell { $0.write(.pinMade(one.id, !kept)) } }
            }
        }
        .padding(.leading, 12)
        .padding(.trailing, 8)
        .frame(minHeight: 64)
        .background(Tint.field, in: RoundedRectangle(cornerRadius: 18))
    }

    /// A live page is the server's own, so it opens in the browser of the phone; the rest, where it was made.
    private func open(_ one: Made) {
        if one.kind == "page" {
            guard let server = graph.session?.server, let page = URL(string: "\(server.origin)/#/paginas/\(one.id)")
            else { return }
            UIApplication.shared.open(page)
        } else if let conversation = one.conversationId {
            way.go(.chat(conversation, []))
        }
    }
}
