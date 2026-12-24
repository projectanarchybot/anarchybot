// Which screen is on, and the way back through them.
import AnarchyShared
import SwiftUI
import UIKit

/// The screens opened from the three of the bar.
enum Screen: Hashable {
    case requests, settings, newBot
    /// A conversation, or one still to be begun with these bots.
    case chat(String?, [String])
}

enum Tab {
    case home, chats, apps
}

/// The screens one is in. The tabs take the place of all of them.
@MainActor @Observable
final class Way {
    var tab = Tab.home
    var path: [Screen] = []

    func go(_ screen: Screen) {
        if path.last != screen { path.append(screen) }
    }

    func show(_ tab: Tab) {
        path = []
        self.tab = tab
    }
}

struct Root: View {
    let graph: Graph
    @Environment(\.scenePhase) private var phase

    var body: some View {
        ZStack {
            Tint.window.ignoresSafeArea()
            if graph.ready {
                if graph.session != nil && graph.team.link != .signedOut {
                    Inside(graph: graph)
                } else {
                    Entrance(graph: graph, expired: graph.session != nil)
                }
            }
        }
        .foregroundStyle(Tint.ink)
        // What the system keeps of the app in the background shows nothing private.
        .overlay { if phase != .active { Veil() } }
        .environment(\.words, graph.words)
        .environment(\.locale, Locale(identifier: graph.choices.language))
        .preferredColorScheme(scheme)
        .task { await graph.begin() }
    }

    private var scheme: ColorScheme? {
        switch graph.choices.theme {
        case "dark": .dark
        case "light": .light
        default: nil
        }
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
        NavigationStack(path: $way.path) {
            Group {
                switch way.tab {
                case .home: Home(graph: graph, way: way)
                case .chats: Chats(graph: graph, way: way)
                case .apps: Apps(graph: graph, way: way)
                }
            }
            .screen()
            .background(SwipeBack())
            .navigationDestination(for: Screen.self) { opened in
                Group {
                    switch opened {
                    case .requests: Requests(graph: graph, way: way)
                    case .settings: Settings(graph: graph)
                    case .newBot: NewBot(graph: graph)
                    case .chat(let id, let agentIds): Chat(graph: graph, id: id, agentIds: agentIds)
                    }
                }
                .screen()
            }
        }
        .onChange(of: graph.asked, initial: true) {
            guard let asked = graph.asked else { return }
            way.tab = .home
            way.path = asked.map { [.chat($0, [])] } ?? []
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

/// The gesture of going back, which the system turns off with its bar.
private struct SwipeBack: UIViewControllerRepresentable {
    final class Finder: UIViewController, UIGestureRecognizerDelegate {
        override func viewDidAppear(_ animated: Bool) {
            super.viewDidAppear(animated)
            navigationController?.interactivePopGestureRecognizer?.delegate = self
            navigationController?.interactivePopGestureRecognizer?.isEnabled = true
        }

        func gestureRecognizerShouldBegin(_: UIGestureRecognizer) -> Bool {
            (navigationController?.viewControllers.count ?? 0) > 1
        }
    }

    func makeUIViewController(context _: Context) -> Finder {
        Finder()
    }

    func updateUIViewController(_: Finder, context _: Context) {}
}
