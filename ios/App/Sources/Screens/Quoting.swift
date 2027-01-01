// The answers a message of the person is about: chosen by "Responder", shown over the field while it is written
// and over the message once said (web/src/conversation/Quotes.svelte, QuotedAbove.svelte).
import AnarchyShared
import SwiftUI

/// How far a message is dragged to reply to it, and the farthest it follows.
private let enough = 56.0
private let farthest = 72.0
/// A drag from this close to the edge is of the gesture of going back.
private let edge = 24.0

struct Quotes: View {
    @Environment(\.pages) private var pages
    let quoting: [Quote]
    let drop: (Quote) -> Void

    var body: some View {
        ForEach(quoting, id: \.self) { quote in
            HStack(spacing: 10) {
                Icon(art: Icons.cornerUpLeft, ink: Tint.muted, size: 16)
                Text(quote.piece).letters(Letters.s13).lineLimit(1).frame(maxWidth: .infinity, alignment: .leading)
                IconButton(art: Icons.x, label: pages.conversing_drop, drawn: 16) { drop(quote) }
            }
            .padding(.leading, 14)
            .frame(minHeight: 48)
            .background(Tint.field, in: RoundedRectangle(cornerRadius: 16))
        }
    }
}

/// A piece of an answer, over the message of the person that is about it.
struct QuotedAbove: View {
    @Environment(\.pages) private var pages
    let piece: String

    var body: some View {
        HStack(spacing: 6) {
            Icon(art: Icons.cornerUpLeft, ink: Tint.muted, size: 14)
                .accessibilityLabel(pages.conversing_about)
            Text(piece).letters(Letters.s13).foregroundStyle(Tint.muted).lineLimit(1)
        }
        .accessibilityElement(children: .combine)
    }
}

/// Dragged to the right, a message is replied to. Where nothing can be replied to, nothing moves.
struct SwipeToReply: ViewModifier {
    let reply: (() -> Void)?
    @GestureState private var moved = 0.0

    func body(content: Content) -> some View {
        content
            .offset(x: moved)
            .background(alignment: .leading) {
                if moved > 0 {
                    Icon(art: Icons.cornerUpLeft, ink: Tint.muted, size: 20).opacity(moved / enough)
                }
            }
            .animation(.snappy, value: moved == 0)
            .simultaneousGesture(drag, including: reply == nil ? .subviews : .all)
    }

    private var drag: some Gesture {
        DragGesture(minimumDistance: 24, coordinateSpace: .global)
            .updating($moved) { value, moved, _ in
                if sideways(value) { moved = min(value.translation.width, farthest) }
            }
            .onEnded { value in
                if sideways(value) && value.translation.width >= enough { reply?() }
            }
    }

    private func sideways(_ value: DragGesture.Value) -> Bool {
        value.startLocation.x > edge && value.translation.width > abs(value.translation.height)
    }
}
