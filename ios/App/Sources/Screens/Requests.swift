// Everything that waits for the person, which a notice leads to.
import AnarchyShared
import SwiftUI

struct Requests: View {
    @Environment(\.words) private var words
    let graph: Graph
    let way: Way

    var body: some View {
        VStack(spacing: 0) {
            Header(title: words.app_channelRequests)
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 14) {
                    if graph.team.workspace?.requests.isEmpty != false {
                        Text(words.app_noRequests).letters().foregroundStyle(Tint.muted)
                    }
                    RequestCards(graph: graph, way: way)
                }
                .padding(.horizontal, 16)
            }
        }
    }
}
