// The apps this program has, as web/src/apps shows them on a phone, with the way to the settings.
import AnarchyShared
import SwiftUI

/// The apps this program has, in the order of the web.
let built = [
    "conversas", "quadro", "rotinas", "agenda", "dinheiro", "listas", "saude", "sobre", "automacoes", "fluxos",
    "arquivos", "email",
]

struct Apps: View {
    @Environment(\.words) var words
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
                    section(words.appsPage_work, built.filter { $0 == "conversas" || appLooks[$0]?.group == "work" })
                    section(words.appsPage_life, built.filter { appLooks[$0]?.group == "life" })
                }
                .padding(.horizontal, 16)
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            Tabs(way: way, waiting: graph.team.workspace?.requests.count ?? 0)
        }
    }

    @ViewBuilder
    private func section(_ title: String, _ keys: [String]) -> some View {
        if !keys.isEmpty {
            Text(title).letters(Letters.s16, .semibold).accessibilityAddTraits(.isHeader)
            // Four columns as on the web.
            LazyVGrid(columns: Array(repeating: GridItem(.flexible(), alignment: .top), count: 4), spacing: 12) {
                ForEach(keys, id: \.self) { app($0) }
            }
        }
    }

    private func app(_ key: String) -> some View {
        Button {
            open(key)
        } label: {
            VStack(spacing: 8) {
                if let look = appLooks[key] {
                    Icon(art: look.icon, ink: tone(look.color), size: 64, lit: true)
                }
                Text(words.apps[key] ?? "")
                    .letters(Letters.s13, .semibold)
                    .multilineTextAlignment(.center)
                    .lineLimit(2)
            }
            .frame(maxWidth: .infinity)
            .padding(.vertical, 6)
            .contentShape(RoundedRectangle(cornerRadius: 14))
        }
        .buttonStyle(.plain)
    }

    private func open(_ key: String) {
        switch key {
        case "conversas": way.show(.chats)
        case "quadro": way.show(.board)
        default: way.go(.page(key))
        }
    }
}
