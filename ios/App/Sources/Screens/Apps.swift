// The apps this part of the program has, with the way to the settings, which the web has here too.
import AnarchyShared
import SwiftUI

struct Apps: View {
    @Environment(\.words) private var words
    let graph: Graph
    let way: Way

    var body: some View {
        VStack(spacing: 0) {
            ScrollView {
                VStack(alignment: .leading, spacing: 14) {
                    HStack {
                        Title(words.apps["apps"] ?? "").frame(maxWidth: .infinity, alignment: .leading)
                        IconButton(art: Icons.settings, label: words.settings) { way.go(.settings) }
                    }
                    .padding(.top, 8)
                    Text(words.appsPage_work).letters(Letters.s16, .semibold)
                    // Four columns as on the web: one app for now.
                    conversations
                }
                .padding(.horizontal, 16)
            }
            Tabs(way: way, waiting: graph.team.workspace?.requests.count ?? 0)
        }
    }

    private var conversations: some View {
        Button {
            way.show(.chats)
        } label: {
            VStack(spacing: 8) {
                if let look = appLooks["conversas"] {
                    Icon(art: look.icon, ink: tone(look.color), size: 64, lit: true)
                }
                Text(words.apps["conversas"] ?? "").letters(Letters.s13, .semibold).lineLimit(1)
            }
            .frame(width: 84)
            .padding(.vertical, 6)
            .contentShape(RoundedRectangle(cornerRadius: 14))
        }
        .buttonStyle(.plain)
    }
}
