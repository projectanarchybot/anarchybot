// The box one writes in, with what is attached to it from the camera, the photos or the files.
import AnarchyShared
import SwiftUI

/// Without a conversation there is nowhere yet for a file to go and no button for one.
struct AskBox: View {
    @Environment(\.words) var words
    @Binding var text: String
    var conversationId: String?
    var graph: Graph?
    var mic: MicButton?
    /// Open from the start where a photo was asked for.
    @State var attaching = false
    let send: () -> Void
    @FocusState var writing: Bool

    var body: some View {
        VStack(spacing: 8) {
            if attaching, let conversationId, let graph {
                AttachMenu(attach: { files in
                    graph.tell { $0.attach(conversationId, files.map(\.named)) }
                }) { attaching = false }
            }
            HStack(alignment: .bottom, spacing: 4) {
                if conversationId != nil {
                    IconButton(art: Icons.plus, label: words.attach) { attaching.toggle() }
                }
                TextField("", text: $text, prompt: Text(words.ask).foregroundStyle(Tint.muted), axis: .vertical)
                    .lineLimit(1...6)
                    .letters(Letters.s16)
                    .tint(Tint.blue)
                    .padding(.leading, conversationId == nil ? 12 : 4)
                    .padding(.vertical, 13)
                    .accessibilityLabel(words.ask)
                    .accessibilityIdentifier("ask")
                    .focused($writing)
                if let mic { mic }
                IconButton(art: Icons.arrowUp, label: words.send, fill: Tint.strong, ink: Tint.onStrong) {
                    if text.allSatisfy(\.isWhitespace) { return }
                    send()
                    // What is asked outside of a conversation opens one: who comes back finds the screen, not its keys.
                    if conversationId == nil { writing = false }
                }
                .accessibilityIdentifier("send")
            }
            .padding(7)
            .boxed(radius: 32, fill: Tint.card, edge: Tint.outline)
        }
    }
}
