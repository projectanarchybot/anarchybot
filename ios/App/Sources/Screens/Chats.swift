// The channels, the bots and the other subjects, as the list of conversations of a phone, over the background
// the person chose.
import AnarchyShared
import SwiftUI

/// The height of the screen from which the scene stands at the top: lower, the headings would lie over the sky.
private let tall = 700.0
private let topHeight = 196.0
private let bandHeight = 200.0
private let fade = 48.0

/// A bot opens its latest subject alone; what that does not open is under "Outros assuntos".
private struct Contacts {
    var bots: [Agent]
    var latest: [String: ConversationSummary] = [:]
    var groups: [ConversationSummary]
    var older: [ConversationSummary]

    init(_ team: TeamState, search: String) {
        let all = team.workspace?.conversations ?? []
        let everyone = team.bots
        for bot in everyone {
            latest[bot.id] = all.first { $0.agentIds == [bot.id] }
        }
        let opened = Set(latest.values.map(\.id))
        let found = { (text: String) in search.isEmpty || text.localizedStandardContains(search) }
        bots = everyone.filter { found($0.name) }
        groups = all.filter { $0.agentIds.count > 1 && found($0.title) }
        older = all.filter { $0.agentIds.count <= 1 && !opened.contains($0.id) && found($0.title) }
    }
}

struct Chats: View {
    @Environment(\.words) var words
    @Environment(\.colorScheme) var scheme
    let graph: Graph
    let way: Way
    @State var search = ""
    @State var searching = false
    @State var photo: UIImage?
    /// How far down the header ends and how far across the name reaches, which the scene keeps clear of.
    @State var named = CGSize.zero
    /// Whether the sky is still what stands under the clock of the system.
    @State var underSky = true
    @FocusState var typing: Bool

    var body: some View {
        let team = graph.team
        let backdrop = self.backdrop
        let tones = backdrop?.tones ?? Tones()
        GeometryReader { screen in
            let above = screen.safeAreaInsets.top
            let sky = backdrop?.way == "top" && screen.size.height + above >= tall
            VStack(spacing: 0) {
                GeometryReader { room in
                    ScrollView {
                        VStack(spacing: 0) {
                            top(backdrop, sky: sky, above: above, width: room.size.width)
                            list(team, tones: tones)
                            if let backdrop, backdrop.way != "top" {
                                band(backdrop, team: team, width: room.size.width)
                            }
                        }
                        .frame(minHeight: room.size.height, alignment: .top)
                    }
                    .scrollDismissesKeyboard(.interactively)
                }
                Tabs(way: way, waiting: team.workspace?.requests.count ?? 0)
            }
            // What scrolls away goes under the menu's colour, not under the clock of the system.
            .overlay(alignment: .top) {
                if !(sky && underSky) {
                    (backdrop?.menu ?? Tint.window).frame(height: above).accessibilityHidden(true)
                }
            }
            .ignoresSafeArea(edges: .top)
            .barInk(backdrop.map { sky && underSky ? $0.skyBar : $0.menuBar })
        }
        .foregroundStyle(tones.ink)
        .environment(\.tones, tones)
        .background(MenuGround(backdrop: backdrop).ignoresSafeArea())
        .task(id: backdrop?.photo?.taken) { photo = await graph.backgroundPhoto(backdrop?.photo?.taken) }
    }

    /// The logo, the name and the search, over the scene where it stands at the top.
    private func top(_ backdrop: Backdrop?, sky: Bool, above: Double, width: Double) -> some View {
        ZStack(alignment: .top) {
            if let backdrop, sky {
                SceneView(
                    backdrop: backdrop, frame: backdrop.frame("top", width: width), width: width,
                    height: topHeight, goesUp: true, clear: CGSize(width: named.width, height: above + named.height),
                    team: graph.team, photo: photo
                )
                .onGeometryChange(for: Bool.self) {
                    $0.frame(in: .global).maxY > above
                } action: {
                    underSky = $0
                }
            }
            header(ink: (sky ? backdrop?.ink : backdrop?.tones.ink) ?? Tint.ink)
                .padding(.top, above)
        }
    }

    private func header(ink: Color) -> some View {
        HStack(spacing: 8) {
            HStack(spacing: 8) {
                Mark(size: 30, ink: ink)
                Text(verbatim: "anarchy")
                    .letters(Letters.s22, .semibold)
                    .foregroundStyle(ink)
                    .lineLimit(1)
                    .accessibilityAddTraits(.isHeader)
            }
            .onGeometryChange(for: Double.self) {
                $0.size.width + 22
            } action: {
                named.width = $0
            }
            Spacer(minLength: 0)
            IconButton(art: Icons.search, label: words.openSearch, ink: ink) {
                searching.toggle()
                typing = searching
                if !searching { search = "" }
            }
            .accessibilityAddTraits(searching ? .isSelected : [])
        }
        .padding(.leading, 22)
        .padding(.trailing, 12)
        .frame(minHeight: 52)
        .onGeometryChange(for: Double.self) {
            $0.size.height
        } action: {
            named.height = $0
        }
    }

    private var backdrop: Backdrop? {
        Backdrop(graph.team.background, dark: scheme == .dark)
    }

    private func list(_ team: TeamState, tones: Tones) -> some View {
        let contacts = Contacts(team, search: search)
        return LazyVStack(alignment: .leading, spacing: 2) {
            if searching {
                PillField(hint: words.openSearch, text: $search, leading: Icons.search, ring: Tint.line)
                    .focused($typing)
                    // A field of the theme's colours, whatever the menu around it.
                    .foregroundStyle(Tint.ink)
                    .background(Tint.window, in: Capsule())
            }
            Offline(graph: graph, retry: false).foregroundStyle(Tint.ink)
            if !contacts.groups.isEmpty {
                heading(words.groupsTitle, tones) { EmptyView() }
                ForEach(contacts.groups) { group in
                    ChannelContact(team: team, group: group) {
                        way.go(.chat(group.id, group.agentIds))
                    }
                }
            }
            heading(words.apps["agentes"] ?? "", tones) {
                if !team.watches {
                    IconButton(art: Icons.plus, label: words.createBot, drawn: 16, ink: tones.ink) { way.go(.newBot) }
                }
            }
            if team.workspace != nil && team.bots.isEmpty {
                Text(words.app_noBots).letters().foregroundStyle(tones.muted).padding(8)
            }
            ForEach(contacts.bots) { bot in
                BotContact(team: team, bot: bot) {
                    way.go(.chat(contacts.latest[bot.id]?.id, [bot.id]))
                }
            }
            if !contacts.older.isEmpty {
                heading(words.olderSubjects, tones) { EmptyView() }
                ForEach(contacts.older) { one in
                    Button {
                        way.go(.chat(one.id, one.agentIds))
                    } label: {
                        Text(one.title)
                            .letters()
                            .foregroundStyle(tones.muted)
                            .lineLimit(2)
                            .padding(.horizontal, 10)
                            .frame(maxWidth: .infinity, minHeight: 48, alignment: .leading)
                            .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                }
            }
        }
        .padding(.horizontal, 12)
    }

    private func heading(_ title: String, _ tones: Tones, @ViewBuilder action: () -> some View) -> some View {
        HStack {
            Heading(title, ink: tones.muted).frame(maxWidth: .infinity, alignment: .leading)
            action()
        }
        .padding(.leading, 10)
        .frame(minHeight: 48)
    }

    /// The scene in what the list leaves free at its foot, coming out of the colour of the menu.
    private func band(_ backdrop: Backdrop, team: TeamState, width: Double) -> some View {
        Color.clear
            .frame(maxHeight: .infinity)
            .overlay(alignment: .bottom) {
                SceneView(
                    backdrop: backdrop, frame: backdrop.frame("band", width: width), width: width,
                    height: bandHeight, team: team, photo: photo)
            }
            .clipped()
            .mask {
                VStack(spacing: 0) {
                    LinearGradient(colors: [.clear, .black], startPoint: .top, endPoint: .bottom)
                        .frame(height: fade)
                    Color.black
                }
            }
            .allowsHitTesting(false)
    }
}

/// One line of the list: what stands before the name and what is said of it at the other end.
private struct ContactRow<Lead: View, Trail: View>: View {
    @Environment(\.dynamicTypeSize) private var size
    let name: String
    var strong = true
    /// What VoiceOver says after the name: the state, which the eyes show by the face, the dots and the count.
    var state = ""
    let action: () -> Void
    @ViewBuilder let lead: Lead
    @ViewBuilder let trail: Trail

    var body: some View {
        Button(action: action) {
            HStack(spacing: 12) {
                lead
                // With the largest letters what is at the end goes under the name.
                let stacked = size.isAccessibilitySize
                let line =
                    stacked
                    ? AnyLayout(VStackLayout(alignment: .leading, spacing: 2))
                    : AnyLayout(HStackLayout(spacing: 12))
                line {
                    Text(name)
                        .letters(Letters.s15, strong ? .semibold : .regular)
                        .lineLimit(2)
                        .frame(maxWidth: .infinity, alignment: .leading)
                    trail
                }
            }
            .padding(.horizontal, 10)
            .padding(.vertical, 6)
            .frame(minHeight: 48)
            .contentShape(RoundedRectangle(cornerRadius: 18))
        }
        .buttonStyle(.plain)
        .accessibilityValue(state)
    }
}

private struct BotContact: View {
    @Environment(\.words) private var words
    @Environment(\.tones) private var tones
    let team: TeamState
    let bot: Agent
    let open: () -> Void

    var body: some View {
        let doing = team.stateOf(bot.id, now: now())
        let waiting = team.workspace?.requests.filter { $0.agentId == bot.id }.count ?? 0
        let answering = doing == .working || doing == .thinking
        let role = bot.role.isEmpty && bot.id == team.assistantId ? words.mainBot : bot.role
        let said = [
            words.botState[doing.rawValue] ?? "", team.atIt(words, bot.id) ?? "",
            waiting > 0 ? "\(waiting) \(words.waitingForYou)" : "",
        ]
        ContactRow(name: bot.name, state: said.filter { !$0.isEmpty }.joined(separator: ". "), action: open) {
            BotFace(shape: bot.shape, tone: tone(bot.color), size: 36, state: doing)
        } trail: {
            if waiting > 0 {
                // Dark on the orange over a background, as drawn.
                Count(number: waiting, ink: tones.over ? inkOnLight : .white)
            } else if answering {
                Dots(size: 4).foregroundStyle(tones.greenInk)
            } else {
                Text(role)
                    .letters(Letters.s13)
                    .foregroundStyle(tones.muted)
                    .lineLimit(1)
                    .multilineTextAlignment(.trailing)
            }
        }
    }
}

private struct ChannelContact: View {
    @Environment(\.words) private var words
    @Environment(\.tones) private var tones
    let team: TeamState
    let group: ConversationSummary
    let open: () -> Void

    var body: some View {
        let asking = team.workspace?.requests.first { $0.conversationId == group.id }
        let answering = team.workspace?.live.contains {
            $0.conversationId == group.id && $0.activity.state == "working"
        }
        let said =
            asking.map { "\(team.agent($0.agentId).name) \(words.waitingForYou)" }
            ?? group.agentIds.map { team.agent($0).name }.joined(separator: ", ")
        ContactRow(name: group.title, strong: group.waiting > 0, state: said, action: open) {
            Icon(art: Icons.hash, ink: tones.muted, size: 16).frame(width: 19)
        } trail: {
            if answering == true {
                Dots(size: 4).foregroundStyle(tones.greenInk)
            } else if group.waiting > 0 {
                Circle().fill(Tint.orange).frame(width: 8, height: 8).accessibilityHidden(true)
            }
        }
    }
}
