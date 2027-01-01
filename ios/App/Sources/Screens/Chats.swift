// The channels, the bots and the other subjects, as the list of conversations of a phone, over the background
// the person chose.
import AnarchyShared
import SwiftUI

/// The height of the screen from which the scene stands at the top: lower, the headings would lie over the sky.
private let tall = 700.0
private let topHeight = 196.0
private let bandHeight = 200.0
private let fade = 48.0

struct Chats: View {
    @Environment(\.words) var words
    @Environment(\.colorScheme) var scheme
    let graph: Graph
    let way: Way
    /// The line of the list whose notices or whose folder are being chosen.
    @State var muting: Movable?
    @State var keeping: Movable?
    @State var naming = false
    @State var photo: UIImage?
    /// How far down the header ends and how far across the name reaches, which the scene keeps clear of.
    @State var named = CGSize.zero
    /// Whether the sky is still what stands under the clock of the system.
    @State var underSky = true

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
        .sheet(item: $muting) { MuteSheet(graph: graph, line: $0) }
        .sheet(item: $keeping) { line in
            KeepIn(team: team, current: team.arranged.shelved.first { $0.id == line.id }?.folder) { folder in
                graph.tell { $0.write(.shelve(line.id, folderId: folder)) }
            }
        }
        .sheet(isPresented: $naming) {
            NameSheet(title: words.newFolder) { name in
                guard let project = team.workspace?.project?.id else { return }
                graph.tell { $0.write(.putFolder(project, newId(), name: name)) }
            }
        }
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
            IconButton(art: Icons.search, label: words.openSearch, ink: ink) { way.go(.search) }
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
        let contacts = ContactList(team)
        return LazyVStack(alignment: .leading, spacing: 2) {
            Offline(graph: graph, retry: false).foregroundStyle(Tint.ink)
            heading(words.groupsTitle, tones) {
                if !team.watches {
                    if team.workspace?.project != nil {
                        IconButton(art: Icons.folderPlus, label: words.newFolder, drawn: 16, ink: tones.ink) {
                            naming = true
                        }
                    }
                    IconButton(art: Icons.plus, label: words.newConversation, drawn: 16, ink: tones.ink) {
                        way.go(.newTalk)
                    }
                }
            }
            ForEach(contacts.groups) { group in
                ChannelContact(team: team, group: group, pinned: contacts.pinned.contains(group.id)) {
                    way.go(.chat(group.id, group.agentIds))
                }
                .contextMenu {
                    arranging(team, channel(group, contacts), pinned: contacts.pinned)
                }
            }
            ForEach(contacts.folders) { folder in
                FolderCard(folder: folder, inside: contacts.inside(folder.id)) { way.go(.folder(folder.id)) }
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
                line(team, bot, among: contacts.bots, contacts)
            }
            ForEach(contacts.shelves) { shelf in
                let shut = graph.choices.shut.contains(shelf.id)
                ShelfHeading(team: team, shelf: shelf, shut: shut) {
                    graph.choices.shut.formSymmetricDifference([shelf.id])
                }
                if !shut {
                    ForEach(shelf.bots) { bot in line(team, bot, among: shelf.bots, contacts) }
                }
            }
            if !contacts.hidden.isEmpty {
                KeptAway(bots: contacts.hidden) {
                    let ids = contacts.hidden.map(\.id)
                    graph.tell { $0.write(.hide(ids, hidden: false)) }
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

    /// One bot, which opens its latest subject alone. The assistant has its place and is not moved.
    @ViewBuilder
    private func line(_ team: TeamState, _ bot: Agent, among: [Agent], _ contacts: ContactList) -> some View {
        let conversation = contacts.latest[bot.id]
        let contact = BotContact(
            team: team, bot: bot, conversation: conversation, pinned: contacts.pinned.contains(bot.id)
        ) {
            way.go(.chat(conversation?.id, [bot.id]))
        }
        if bot.id == team.assistantId {
            contact
        } else {
            contact.contextMenu {
                let rows = among.map(\.id).filter { $0 != team.assistantId }
                arranging(
                    team,
                    Movable(kind: .bot, id: bot.id, name: bot.name, conversationId: conversation?.id, rows: rows),
                    pinned: contacts.pinned)
            }
        }
    }

    private func channel(_ group: ConversationSummary, _ contacts: ContactList) -> Movable {
        Movable(
            kind: .group, id: group.id, name: group.title, conversationId: group.id, rows: contacts.groups.map(\.id))
    }

    private func arranging(_ team: TeamState, _ line: Movable, pinned: Set<String>) -> some View {
        ArrangeChoices(
            graph: graph, team: team, line: line, pinned: pinned, mute: { muting = line }, keep: { keeping = line })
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
    @Environment(\.words) private var words
    @Environment(\.tones) private var tones
    let name: String
    var strong = true
    var pinned = false
    /// What VoiceOver says after the name: the state, which the eyes show by the face, the dots and the count.
    var state: [String] = []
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
                    if pinned { Icon(art: Icons.pin, ink: tones.muted, size: 13) }
                    trail
                }
            }
            .padding(.horizontal, 10)
            .padding(.vertical, 6)
            .frame(minHeight: 48)
            .contentShape(RoundedRectangle(cornerRadius: 18))
        }
        .buttonStyle(.plain)
        .accessibilityValue(
            (state + (pinned ? [words.adjust_pinned] : [])).filter { !$0.isEmpty }.joined(separator: ". "))
    }
}

/// The orange point of what asks to be looked at.
private struct News: View {
    var body: some View {
        Circle().fill(Tint.orange).frame(width: 8, height: 8).accessibilityHidden(true)
    }
}

private struct BotContact: View {
    @Environment(\.words) private var words
    @Environment(\.locale) private var locale
    @Environment(\.tones) private var tones
    let team: TeamState
    let bot: Agent
    let conversation: ConversationSummary?
    let pinned: Bool
    let open: () -> Void

    var body: some View {
        let doing = team.stateOf(bot.id, now: now())
        let waiting = team.workspace?.requests.filter { $0.agentId == bot.id }.count ?? 0
        let answering = doing == .working || doing == .thinking
        let role = bot.role.isEmpty && bot.id == team.assistantId ? words.mainBot : bot.role
        let unread = conversation.map { team.arranged.unread.contains($0.id) } ?? false
        let said = [
            words.botState[doing.rawValue] ?? "", paused(waiting) ?? team.atIt(words, bot.id) ?? "",
            unread ? words.unread : "", waiting > 0 ? "\(waiting) \(words.waitingForYou)" : "",
        ]
        ContactRow(name: bot.name, strong: unread, pinned: pinned, state: said, action: open) {
            BotFace(shape: bot.shape, tone: tone(bot.color), size: 36, state: doing)
        } trail: {
            if unread { News() }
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

    /// When a bot in pause comes back, unless something of it waits for the person.
    private func paused(_ waiting: Int) -> String? {
        guard waiting == 0, let until = bot.pausedUntil, until > now() else { return nil }
        let coming = words.comingIn(until, locale: locale)
        let today = Days.text(at: until) == Days.text(at: now())
        return words.pill_pausedLine(today ? words.atTime(coming) : coming)
    }
}

private struct ChannelContact: View {
    @Environment(\.words) private var words
    @Environment(\.tones) private var tones
    let team: TeamState
    let group: ConversationSummary
    let pinned: Bool
    let open: () -> Void

    var body: some View {
        let asking = team.workspace?.requests.first { $0.conversationId == group.id }
        let answering =
            team.workspace?.live.contains {
                $0.conversationId == group.id && $0.activity.state == "working"
            } == true
        let unread = team.arranged.unread.contains(group.id)
        let waiting = group.waiting > 0 || asking != nil
        let said = [
            answering ? words.botState["working"] ?? "" : "", unread ? words.unread : "",
            asking.map { "\(team.agent($0.agentId).name) \(words.waitingForYou)" } ?? "", group.latest,
        ]
        ContactRow(
            name: group.title, strong: unread || waiting, pinned: pinned, state: said, action: open
        ) {
            Icon(art: Icons.hash, ink: tones.muted, size: 16).frame(width: 19)
        } trail: {
            if answering { Dots(size: 4).foregroundStyle(tones.greenInk) }
            if unread || waiting { News() }
        }
    }
}

/// A folder over the bots it holds; shut, their faces and how many wait.
private struct ShelfHeading: View {
    @Environment(\.words) private var words
    @Environment(\.tones) private var tones
    let team: TeamState
    let shelf: ContactList.Shelf
    let shut: Bool
    let turn: () -> Void

    var body: some View {
        let ids = Set(shelf.bots.map(\.id))
        let waiting = team.workspace?.requests.filter { ids.contains($0.agentId) }.count ?? 0
        Button(action: turn) {
            HStack(spacing: 8) {
                Icon(art: shut ? Icons.chevronRight : Icons.chevronDown, ink: tones.muted, size: 16)
                Text(shelf.folder.name)
                    .letters(Letters.s13, .semibold)
                    .lineLimit(1)
                    .frame(maxWidth: .infinity, alignment: .leading)
                if shut {
                    BotStack(bots: Array(shelf.bots.prefix(3)), size: 24)
                    if waiting > 0 { Count(number: waiting, ink: tones.over ? inkOnLight : .white) }
                } else {
                    Text(String(shelf.bots.count)).letters(Letters.s13).foregroundStyle(tones.muted)
                }
            }
            .padding(.horizontal, 4)
            .frame(minHeight: 48)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(.isHeader)
        .accessibilityValue(shut && waiting > 0 ? "\(waiting) \(words.waitingForYou)" : "")
    }
}

/// The bots that are not listed, with the way back.
private struct KeptAway: View {
    @Environment(\.words) private var words
    @Environment(\.tones) private var tones
    let bots: [Agent]
    let show: () -> Void

    var body: some View {
        let names = bots.map(\.name).joined(separator: ", ")
        HStack(spacing: 12) {
            Icon(art: Icons.eye, ink: tones.muted, size: 18)
            VStack(alignment: .leading, spacing: 2) {
                Text(words.teamCare_hiddenCount(bots.count)).letters(Letters.s15, .semibold)
                Text(names).letters(Letters.s13).foregroundStyle(tones.muted).lineLimit(2)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            PillButton(text: words.teamCare_show, height: 44, action: show)
                .accessibilityLabel("\(words.teamCare_show): \(names)")
        }
        .padding(.horizontal, 10)
        .padding(.vertical, 6)
    }
}
