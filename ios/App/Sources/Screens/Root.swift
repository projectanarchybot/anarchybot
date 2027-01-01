// Which screen is on, and the way back through them.
import AnarchyShared
import SwiftUI
import UIKit

/// The screens opened from the three of the bar.
enum Screen: Hashable {
    case requests, settings, newBot, help
    /// A section of the settings.
    case section(SettingsSection)
    /// A page opened from the apps, by its key there.
    case page(String)
    /// One thing of an app opened on its own, by what that page calls it.
    case form(String, String)
    /// A conversation, or one still to be begun with these bots.
    case chat(String?, [String])
    /// A conversation still to be begun, with something already in the box.
    case begin(String, String)
    /// A conversation opened at a message the search found.
    case found(String, String)
    case search, newTalk
    case folder(String)
    /// A conversation with this bot to note the receipt of a photo.
    case receipt(String)
    /// Where the meeting of this group is marked.
    case meeting(String)
}

enum Tab {
    case home, chats, board, apps
}

/// The screens one is in. The tabs take the place of all of them.
@MainActor @Observable
final class Way {
    var tab = Tab.home
    var path: [Screen] = []
    /// A form has changes that were not saved: the gesture of going back would lose them.
    var unsaved = false

    func go(_ screen: Screen) {
        if path.last != screen { path.append(screen) }
    }

    /// A conversation with the request written and not sent; with no bot, making the first.
    func ask(_ team: TeamState, _ request: String) {
        if let helper = team.bots.first {
            go(.begin(helper.id, request))
        } else {
            go(.newBot)
        }
    }

    func show(_ tab: Tab) {
        path = []
        self.tab = tab
    }
}

struct Root: View {
    let graph: Graph
    /// The opening plays once, when the app starts.
    @State private var opened = false

    var body: some View {
        ZStack {
            Tint.window.ignoresSafeArea()
            if graph.ready {
                if graph.session != nil && graph.team.link != .signedOut {
                    // Neither of the two whole screens signs anybody out, nor loses what waits to be sent.
                    switch graph.team.link {
                    case .appTooOld: AppOld(graph: graph)
                    case .serverTooOld(let name): ServerOld(graph: graph, name: name)
                    default: Inside(graph: graph)
                    }
                } else {
                    Entrance(graph: graph, expired: graph.session != nil)
                }
            }
        }
        .foregroundStyle(Tint.ink)
        .overlay {
            if !opened { Opening(ready: graph.ready) { opened = true } }
        }
        .veiled()
        .onChange(of: graph.locked, initial: true) { LockCover.shared.follow(graph) }
        .environment(\.words, graph.words)
        .environment(\.pages, graph.pages)
        .environment(\.locale, Locale(identifier: graph.choices.language))
        .preferredColorScheme(scheme)
        .task { await graph.begin() }
        .onReceive(NotificationCenter.default.publisher(for: .placeAsked)) { _ in graph.takeAskedPlace() }
    }

    private var scheme: ColorScheme? {
        switch graph.choices.theme {
        case "dark": .dark
        case "light": .light
        default: nil
        }
    }
}

extension View {
    /// What the system keeps of the app in the background shows nothing private.
    func veiled() -> some View {
        modifier(Veiled())
    }
}

private struct Veiled: ViewModifier {
    @Environment(\.scenePhase) private var phase

    func body(content: Content) -> some View {
        content.overlay { if phase != .active { Veil() } }
    }
}

private struct Veil: View {
    var body: some View {
        ZStack {
            Tint.window
            Mark(size: 72)
        }
        .ignoresSafeArea()
    }
}

private struct Inside: View {
    let graph: Graph
    @State private var way = Way()

    var body: some View {
        VStack(spacing: 0) {
            CallStrip(graph: graph)
            screens
                .modifier(CopyAsk(graph: graph))
                .modifier(ArrivalAsk(graph: graph))
                .modifier(ServerNews(graph: graph))
        }
        .fullScreenCover(isPresented: calling) { CallCover(graph: graph) }
        .modifier(ServiceOpened(graph: graph, way: way))
        .sheet(isPresented: unshared) {
            SheetBox {
                Failure(text: graph.unshared ?? "")
                Submit(text: graph.pages.shelf_close) { graph.unshared = nil }
            }
        }
    }

    /// The tab and the screens over it of a place the web addresses.
    private func route(_ place: String) -> (tab: Tab, path: [Screen]) {
        // The consumption has a page of its own, which the settings only lead to.
        switch place == "#/uso" ? nil : settingsPlace(place, graph.team.who) {
        case .entry: return (.home, [.settings])
        case .section(let section): return (.home, [.settings, .section(section)])
        case nil: break
        }
        switch place.split(separator: "/").dropFirst().first {
        case "quadro": return (.board, [])
        default: return (.home, screen(place).map { [$0] } ?? [])
        }
    }

    /// The screen of a place the web addresses; nothing is the first one.
    private func screen(_ place: String) -> Screen? {
        let parts = place.dropFirst(2).split(separator: "/").map(String.init)
        let words = graph.words
        switch parts.first {
        case "conversa" where parts.count == 2: return .chat(parts[1], [])
        case "novo-bot": return .newBot
        case "nova" where parts.count == 1: return .newTalk
        case "email" where parts.count == 2: return .form("email", parts[1])
        case "pedidos": return .requests
        case "agentes" where parts.count == 2: return .form("agentes", parts[1])
        case "limites", "pessoas": return .page(parts[0])
        case let app? where built.contains(app) && app != "conversas" && app != "quadro": return .page(app)
        case "nova" where parts.count > 1:
            let bot = parts[1]
            switch parts.count > 2 ? parts[2] : "" {
            case "gasto":
                return .begin(bot, words.app_draftExpense + parts.dropFirst(3).joined(separator: "/"))
            case "tarefa": return .begin(bot, words.app_draftTask)
            case "lista": return .begin(bot, words.app_draftList)
            case "semana": return .begin(bot, words.offering_changeAsk)
            case "ligar":
                let latest = graph.team.workspace?.conversations.filter { $0.agentIds == [bot] }
                    .max { $0.updatedAt < $1.updatedAt }
                guard let latest else { return .chat(nil, [bot]) }
                Task { await graph.ring(latest.id, bot, from: .new) }
                return .chat(latest.id, [])
            default: return .chat(nil, [bot])
            }
        default: return nil
        }
    }

    private var unshared: Binding<Bool> {
        Binding(get: { graph.unshared != nil }, set: { if !$0 { graph.unshared = nil } })
    }

    /// A call covers the app until it is put away.
    private var calling: Binding<Bool> {
        Binding(
            get: { graph.call?.minimized == false },
            set: { if !$0 { graph.call?.minimized = true } })
    }

    private var screens: some View {
        NavigationStack(path: $way.path) {
            Group {
                switch way.tab {
                case .home: Home(graph: graph, way: way)
                case .chats: Chats(graph: graph, way: way)
                case .board: BoardScreen(graph: graph, way: way)
                case .apps: Apps(graph: graph, way: way)
                }
            }
            .screen()
            .background(SwipeBack { !way.unsaved })
            .navigationDestination(for: Screen.self) { opened in
                Group {
                    switch opened {
                    case .requests: Requests(graph: graph, way: way)
                    case .settings: Settings(graph: graph, way: way)
                    case .help: HelpScreen(graph: graph)
                    case .section(let section): SettingsPage(graph: graph, way: way, section: section)
                    case .newBot: NewBot(graph: graph, way: way)
                    case .page(let key): Page(graph: graph, way: way, key: key)
                    case .form(let app, let arg): FormPage(graph: graph, way: way, app: app, arg: arg)
                    case .chat(let id, let agentIds): Chat(graph: graph, id: id, agentIds: agentIds)
                    case .begin(let bot, let draft): Chat(graph: graph, id: nil, agentIds: [bot], draft: draft)
                    case .found(let id, let messageId):
                        let agentIds = graph.team.workspace?.conversations.first { $0.id == id }?.agentIds
                        Chat(graph: graph, id: id, agentIds: agentIds ?? [], seek: messageId)
                    case .meeting(let id): MeetingScreen(graph: graph, conversationId: id)
                    case .search: Search(graph: graph, way: way)
                    case .newTalk: NewTalk(graph: graph, way: way)
                    case .folder(let id): FolderScreen(graph: graph, way: way, folderId: id)
                    case .receipt(let bot):
                        Chat(
                            graph: graph, id: nil, agentIds: [bot], draft: graph.pages.things_photoRequest,
                            photo: true)
                    }
                }
                .screen()
            }
        }
        .onChange(of: graph.asked, initial: true) {
            guard let asked = graph.asked else { return }
            let found = asked.map(route)
            way.tab = found?.tab ?? .home
            way.path = found?.path ?? []
            graph.asked = nil
        }
    }
}

extension View {
    /// A screen of the app, under a bar of its own.
    fileprivate func screen() -> some View {
        frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
            .background(Tint.window)
            .toolbar(.hidden, for: .navigationBar)
    }
}

/// The page of one app.
private struct Page: View {
    let graph: Graph
    let way: Way
    let key: String

    var body: some View {
        switch key {
        case "agenda": AgendaScreen(graph: graph, way: way)
        case "rotinas": RoutinesScreen(graph: graph, way: way)
        case "dinheiro": MoneyScreen(graph: graph, way: way)
        case "saude": HealthScreen(graph: graph, way: way)
        case "listas": ListsScreen(graph: graph, way: way)
        case "sobre": AboutScreen(graph: graph, way: way)
        case "automacoes": AutomationsScreen(graph: graph, way: way)
        case "fluxos": FlowsScreen(graph: graph, way: way)
        case "agentes": BotsScreen(graph: graph, way: way)
        case "uso": UsageScreen(graph: graph, way: way)
        case "limites": LimitsScreen(graph: graph)
        case "pessoas": PeopleScreen(graph: graph)
        case "arquivos": FilesScreen(graph: graph)
        case "prontos": ShopScreen(graph: graph, way: way)
        case "email": MailScreen(graph: graph, way: way)
        default: EmptyView()
        }
    }
}

/// One thing of an app.
private struct FormPage: View {
    let graph: Graph
    let way: Way
    let app: String
    let arg: String

    var body: some View {
        switch app {
        case "rotinas": RoutineScreen(graph: graph, way: way, arg: arg)
        case "listas": ListScreen(graph: graph, way: way, address: arg)
        case "automacoes": AutomationScreen(graph: graph, way: way, arg: arg)
        case "fluxos": FlowScreen(graph: graph, way: way, arg: arg)
        case "agentes": BotScreen(graph: graph, way: way, id: arg)
        case "email": LetterScreen(graph: graph, way: way, id: arg)
        default: EmptyView()
        }
    }
}

/// The gesture of going back, which the system turns off with its bar.
private struct SwipeBack: UIViewControllerRepresentable {
    let free: () -> Bool

    final class Finder: UIViewController, UIGestureRecognizerDelegate {
        var free: () -> Bool = { true }

        override func viewDidAppear(_ animated: Bool) {
            super.viewDidAppear(animated)
            navigationController?.interactivePopGestureRecognizer?.delegate = self
            navigationController?.interactivePopGestureRecognizer?.isEnabled = true
        }

        func gestureRecognizerShouldBegin(_: UIGestureRecognizer) -> Bool {
            free() && (navigationController?.viewControllers.count ?? 0) > 1
        }
    }

    func makeUIViewController(context _: Context) -> Finder {
        Finder()
    }

    func updateUIViewController(_ finder: Finder, context _: Context) {
        finder.free = free
    }
}
