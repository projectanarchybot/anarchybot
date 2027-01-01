// What the store opens with: the table of services and what is said of them, packed with the app and read
// only here, and the marks it draws.
import AnarchyShared
import SwiftUI
import UIKit

struct ShopData: Sendable {
    let table: ShopTable
    let said: ShopSaid

    /// Read away from the screen: the two are long.
    static func read(_ tongue: String) async -> ShopData? {
        await Task.detached {
            guard let table = packed(ShopTable.self, "store_table"), let said = packed(ShopSaid.self, "store_\(tongue)")
            else { return nil }
            return ShopData(table: table, said: said)
        }.value
    }
}

private func packed<Read: Decodable>(_: Read.Type, _ name: String) -> Read? {
    guard let url = Bundle.main.url(forResource: name, withExtension: "json"), let data = try? Data(contentsOf: url)
    else { return nil }
    return try? JSONDecoder().decode(Read.self, from: data)
}

extension View {
    /// Reads the store once it is shown, and asks again what is linked whenever the server says it changed.
    func followingStore(_ graph: Graph, _ data: Binding<ShopData?>) -> some View {
        task(id: graph.choices.language) { data.wrappedValue = await ShopData.read(graph.choices.language) }
            .task(id: graph.team.workspace?.connectorsRev) { graph.tell { $0.read(Questions.storeSettings) } }
    }
}

extension TeamState {
    var storeSettings: StoreSettings? { answer(Questions.storeSettings) }
}

/// The drawing of what has no mark.
private struct Globe: View {
    let size: Double

    var body: some View {
        Icon(art: Icons.globe, ink: Tint.muted, size: size * 0.6).frame(width: size, height: size)
    }
}

/// The official mark of a service of the store, or that of who answers at its address.
struct ServiceMark: View {
    let service: ListedService
    var size = 36.0

    var body: some View {
        BrandMark(brand: "store-\(service.key)", size: size) {
            BrandMark(brand: brandAt(service.address), size: size) { Globe(size: size) }
        }
    }
}

/// The picture of the site of one added by hand, when the server has one.
struct ConnectorMark: View {
    let graph: Graph
    let connector: Connector
    var size = 36.0
    @State private var picture: UIImage?

    var body: some View {
        Group {
            if let picture {
                MarkPicture(picture: picture, size: size)
            } else {
                BrandMark(brand: brandAt(connector.address), size: size) { Globe(size: size) }
            }
        }
        .task(id: connector.id) {
            guard connector.icon, let session = graph.session else { return }
            picture = await session.connectorIcon(connector.id).flatMap(UIImage.init(data:))
        }
    }
}
