// The apps this program has, as web/src/apps shows them on a phone, with the way to the settings.
import AnarchyShared
import SwiftUI

/// The apps this program has, in the order of the web.
let built = [
    "conversas", "quadro", "rotinas", "agenda", "dinheiro", "listas", "saude", "sobre", "automacoes", "fluxos",
    "prontos", "agentes", "uso",
    "arquivos", "email",
]

struct Apps: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let graph: Graph
    let way: Way
    @State private var query = ""
    @State private var arranging = false

    var body: some View {
        VStack(spacing: 0) {
            ScrollView {
                VStack(alignment: .leading, spacing: 14) {
                    HStack {
                        Title(words.apps["apps"] ?? "").frame(maxWidth: .infinity, alignment: .leading)
                        PillButton(
                            text: arranging ? pages.appsPage_arranged : pages.appsPage_arrange, fill: .quiet,
                            height: 44
                        ) { arranging.toggle() }
                        .accessibilityIdentifier("arrangeApps")
                        IconButton(art: Icons.settings, label: words.settings) { way.go(.settings) }
                    }
                    .padding(.top, 8)
                    PillField(hint: words.appsPage_search, text: $query, leading: Icons.search)
                        .accessibilityIdentifier("searchApps")
                    section(words.appsPage_work, listed.filter { $0 == "conversas" || appLooks[$0]?.group == "work" })
                    section(words.appsPage_life, listed.filter { appLooks[$0]?.group == "life" })
                    section(
                        pages.appsPage_more, listed.filter { appLooks[$0]?.group == "more" },
                        note: pages.appsPage_moreNote)
                    tip
                }
                .padding(.horizontal, 16)
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            Tabs(way: way, waiting: graph.team.workspace?.requests.count ?? 0)
        }
    }

    private var listed: [String] {
        let wanted = plain(query.trimmingCharacters(in: .whitespacesAndNewlines))
        return built.filter { wanted.isEmpty || plain(words.apps[$0] ?? "").contains(wanted) }
    }

    /// An app of those hidden on the menu offers to be put in it, and every one does while it is arranged.
    private func asCard(_ key: String, _ shown: [String]) -> Bool {
        arranging || (appLooks[key]?.group == "more" && !shown.contains(key))
    }

    @ViewBuilder
    private var tip: some View {
        let team = graph.team
        if let main = team.assistantId.map(team.agent), !team.watches {
            Button {
                way.show(.home)
            } label: {
                HStack(spacing: 12) {
                    BotFace(shape: main.shape, tone: tone(main.color), size: 44, state: .listening)
                    Text(words.appsPage_tip).letters().frame(maxWidth: .infinity, alignment: .leading)
                }
                .padding(14)
                .boxed(radius: 22)
                .contentShape(RoundedRectangle(cornerRadius: 22))
            }
            .buttonStyle(.plain)
        }
    }

    @ViewBuilder
    private func section(_ title: String, _ keys: [String], note: String = "") -> some View {
        if !keys.isEmpty {
            Text(title).letters(Letters.s16, .semibold).accessibilityAddTraits(.isHeader)
            if !note.isEmpty { Text(note).letters().foregroundStyle(Tint.muted) }
            let shown = inBar(advanced: true, chosen: graph.team.arranged.apps)
            let cards = keys.filter { asCard($0, shown) }
            // Four columns as on the web; a card takes the width of two.
            grid(keys.filter { !cards.contains($0) }, columns: 4) { app($0) }
            grid(cards, columns: 2) { card($0, inMenu: shown.contains($0)) }
        }
    }

    @ViewBuilder
    private func grid(_ keys: [String], columns: Int, @ViewBuilder cell: @escaping (String) -> some View)
        -> some View
    {
        if !keys.isEmpty {
            LazyVGrid(
                columns: Array(repeating: GridItem(.flexible(), alignment: .top), count: columns), spacing: 12
            ) {
                ForEach(keys, id: \.self) { cell($0) }
            }
        }
    }

    /// The card of an app while the menu is arranged: what it is for, and the way in or out of the menu.
    private func card(_ key: String, inMenu: Bool) -> some View {
        let name = words.apps[key] ?? ""
        return VStack(alignment: .leading, spacing: 12) {
            Button {
                open(key)
            } label: {
                VStack(alignment: .leading, spacing: 12) {
                    if let look = appLooks[key] { Icon(art: look.icon, ink: tone(look.color), size: 52, lit: true) }
                    Text(name).letters(Letters.s16, .semibold)
                    Note(words.appNotes[key] ?? "")
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            PillButton(text: inMenu ? pages.appsPage_takeOut : pages.appsPage_put, height: 44, wide: true) {
                move(key, into: !inMenu)
            }
            .accessibilityLabel(inMenu ? pages.appsPage_takeOutNamed(name) : pages.appsPage_putNamed(name))
        }
        .padding(18)
        .boxed(radius: 26)
    }

    /// The menu is moved on the server, which has to hold it first.
    private func move(_ key: String, into: Bool) {
        let chosen = graph.team.arranged.apps
        let held = chosen.isEmpty ? menuOf([]) : chosen
        let place = placeInMenu(key, chosen: held)
        graph.tell { session in
            if chosen.isEmpty { session.write(.startMenu(held)) }
            session.write(.arrangeApp(key, pinned: into, before: place))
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
