// A picture of each widget as it is drawn, light, dark and with the largest letters, with invented things of
// an invented house. What they are compared with is the drawings `widgets` and `widgetsios`.
import AnarchyShared
import SwiftUI
import UIKit
import WidgetKit
import XCTest

@testable import Anarchy

private let server = "https://casa.exemplo.com"
/// Wednesday, 23 December 2026, 09:40.
private let now: Int64 = 1_798_018_800_000

private let workspace = """
    {"me":{"id":"owner"},
     "agents":[{"id":"nina","name":"Nina","shape":"flower","color":"violet"},
               {"id":"ivo","name":"Ivo","shape":"drop","color":"green"}],
     "conversations":[{"id":"c","title":"Comparar preços","agentIds":["nina"]},
                      {"id":"e","title":"Escola","agentIds":["ivo"]}],
     "requests":[{"conversationId":"e","messageId":"m","agentId":"ivo","title":"Resposta para a escola do Théo",
                  "approval":{"id":"a","kind":"press"}}],
     "live":[{"conversationId":"c","activity":{"agentId":"nina","state":"working"}}],
     "runs":[{"id":"r","conversationId":"c","name":"Viagem para Recife","state":"running","step":2,
              "steps":[{"agentId":"nina","title":"Pesquisar"},{"agentId":"ivo","title":"Conferir"},
                       {"title":"Escolher"},{"agentId":"nina","title":"Agenda"}]}]}
    """

private let things = """
    [{"id":"t1","kind":"task","title":"Ligar para o banco","day":"2026-12-23"},
     {"id":"t2","kind":"task","title":"Separar documentos","day":"2026-12-23"},
     {"id":"h","kind":"habit","title":"Copos","data":{"per_week":8,"marks":["2026-12-23","2026-12-23"]}},
     {"id":"v","kind":"medicine","title":"Vitamina D","data":{"times":["09:40"]}},
     {"id":"p","kind":"parcel","title":"Livro","day":"2026-12-23"},
     {"id":"b","kind":"bill","title":"Conta de luz","day":"2026-12-24",
      "data":{"amount":{"cents":18400,"currency":"BRL"}}},
     {"id":"d","kind":"meal","title":"Frango assado","day":"2026-12-23","data":{"ingredients":["batata"]}},
     {"id":"l1","kind":"entry","list":"Mercado","title":"Leite","doneAt":1798000000000},
     {"id":"l2","kind":"entry","list":"Mercado","title":"Pão"},
     {"id":"l3","kind":"entry","list":"Mercado","title":"Café"}]
    """

private func sizes(_ widget: Glance) -> [(WidgetFamily, CGSize)] {
    let small = (WidgetFamily.systemSmall, CGSize(width: 158, height: 158))
    let medium = (WidgetFamily.systemMedium, CGSize(width: 338, height: 158))
    let large = (WidgetFamily.systemLarge, CGSize(width: 338, height: 354))
    let circle = (WidgetFamily.accessoryCircular, CGSize(width: 76, height: 76))
    return switch widget {
    case .ask: [medium, small, circle]
    case .waiting: [medium, (.accessoryRectangular, CGSize(width: 172, height: 76))]
    case .day: [large, small, (.accessoryInline, CGSize(width: 234, height: 26))]
    case .habit: [small, circle]
    case .bot, .medicine, .parcel, .money: [small]
    case .team, .tasks, .bill, .menu, .progress, .morning: [medium]
    case .shopping, .board, .week: [large]
    }
}

final class WidgetPicturesTests: XCTestCase {
    @MainActor
    func testEveryWidgetIsDrawn() throws {
        let decoder = JSONDecoder()
        var team = TeamState()
        team.workspace = try decoder.decode(Workspace.self, from: Data(workspace.utf8))
        let items = try decoder.decode([Item].self, from: Data(things.utf8))
        var fetched = Fetched()
        fetched.server = server
        fetched.person = team.me
        fetched.at = now
        fetched.items = Dictionary(grouping: items, by: \.kind)
        let spent = #"{"currency":"BRL","total":124000,"ceiling":200000,"month":"2026-12"}"#
        fetched.spent = try decoder.decode(Spent.self, from: Data(spent.utf8))
        let week = #"[{"label":"Treinos","done":2,"of":3},{"label":"Água","done":5,"of":8}]"#
        fetched.week = try decoder.decode([WeekNumber].self, from: Data(week.utf8))
        let words = AnarchyShared.words(for: "pt")

        for widget in Glance.allCases {
            let choice = Picked(server: server, person: team.me, bot: "nina", money: true)
            let input = Input(
                words: words, team: team, choice: widget == .waiting ? nil : choice, server: server,
                fetched: fetched, pending: [], now: now)
            let shown = Shown(
                date: Date(), glimpse: glimpse(of: widget, input), words: words, language: "pt", server: server,
                person: team.me)
            for (family, size) in sizes(widget) {
                try draw(shown, family, size, "widget-\(widget.rawValue)-\(Int(size.width))")
            }
        }
    }

    @MainActor
    private func draw(_ shown: Shown, _ family: WidgetFamily, _ size: CGSize, _ name: String) throws {
        let screens = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
        let screen = try XCTUnwrap(screens.first, "the app of the tests is on no screen")
        let locked = [.accessoryCircular, .accessoryRectangular, .accessoryInline].contains(family)
        let looks: [(String, ColorScheme, DynamicTypeSize)] = [
            ("claro", .light, .large), ("escuro", .dark, .large), ("letra-maxima", .light, .accessibility5),
        ]
        for (look, scheme, letters) in looks {
            let view = Group {
                if locked {
                    LockView(shown: shown, family: family).foregroundStyle(.white).background(Color.black)
                } else {
                    HomeView(shown: shown, family: family).padding(16).background(Tint.card)
                        .foregroundStyle(Tint.ink)
                }
            }
            .frame(width: size.width, height: size.height)
            .clipShape(RoundedRectangle(cornerRadius: 22))
            .environment(\.words, shown.words)
            .dynamicTypeSize(letters)
            let host = UIHostingController(rootView: view.ignoresSafeArea())
            host.overrideUserInterfaceStyle = scheme == .dark || locked ? .dark : .light
            let window = UIWindow(windowScene: screen)
            window.frame = CGRect(origin: .zero, size: size)
            window.rootViewController = host
            window.isHidden = false
            window.layoutIfNeeded()
            let picture = UIGraphicsImageRenderer(size: size).image { _ in
                XCTAssertTrue(window.drawHierarchy(in: window.bounds, afterScreenUpdates: true))
            }
            let kept = XCTAttachment(image: picture)
            kept.name = "\(name)-\(look)"
            kept.lifetime = .keepAlways
            add(kept)
            window.isHidden = true
        }
    }
}
