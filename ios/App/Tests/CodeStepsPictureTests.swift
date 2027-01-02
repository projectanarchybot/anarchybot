// Signing in by a code the maker gives, as the sheet of an account shows it, in both its ways: the
// code copied by the button that opens the page, and the code the page already has.
import AnarchyShared
import SwiftUI
import XCTest

@testable import Anarchy
@testable import AnarchyShared

final class CodeStepsPictureTests: XCTestCase {
    @MainActor
    func testBothWaysOfTheCodeAreDrawn() throws {
        let typed = """
            {"id":"a","step":"waiting","address":"https://auth.openai.com/codex/device","code":"KD7F-4MQ2R"}
            """
        let carried = """
            {"id":"b","step":"waiting","address":"https://www.kimi.com/code?user_code=WXYZ-9K2Q",
            "code":"WXYZ-9K2Q","codeCarried":true}
            """
        for (name, json) in [("codigo-copiar", typed), ("codigo-no-endereco", carried)] {
            let entry = try JSONDecoder().decode(AccountEntry.self, from: Data(json.utf8))
            try draw(name) {
                VStack(alignment: .leading, spacing: 16) { CodeSteps(entry: entry) { _ in } }.padding(16)
            }
        }
    }
}
