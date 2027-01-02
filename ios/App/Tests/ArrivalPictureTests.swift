// "É você entrando?", in the light, in the dark and with the largest letters. It only shows while somebody
// waits to get in, so it is drawn with what the server would say of them.
import SwiftUI
import XCTest

@testable import Anarchy
@testable import AnarchyShared

final class ArrivalPictureTests: XCTestCase {
    @MainActor
    func testTheAskOfWhoComesInIsDrawn() throws {
        try draw("e-voce-entrando") {
            ArrivalSheet(arrival: Arrival(id: "a1", device: "Safari no iPhone")) { _ in nil }
        }
    }
}
