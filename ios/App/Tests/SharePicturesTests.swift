// What is shared to the app, as its sheet shows it: the extension of the system cannot be walked by the tests, so
// its screen is drawn with what would come.
import XCTest

@testable import Anarchy
@testable import AnarchyShared

final class SharePicturesTests: XCTestCase {
    @MainActor
    func testWhatIsSharedIsDrawn() throws {
        var team = TeamState()
        team.workspace = Workspace()
        team.workspace?.agents = [Agent(id: "n", name: "Nina")]
        let came = Came(
            files: [Came.File(id: 0, name: "orçamento da reforma.pdf", bytes: 184_000)],
            text: "https://exemplo.com/receita")
        try draw("compartilhar") { ShareView(team: team, came: came, send: { _, _, _ in }, close: {}) }
        try draw("compartilhar-enviado") {
            ShareView(team: team, came: came, ended: "Guardado.", send: { _, _, _ in }, close: {})
        }
        try draw("compartilhar-sem-bot") {
            ShareView(team: TeamState(), came: Came(), send: { _, _, _ in }, close: {})
        }
    }
}
