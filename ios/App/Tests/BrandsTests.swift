// A mark that did not go into the app would leave a plain drawing where the company's own belongs.
import AnarchyShared
import Testing

@testable import Anarchy

@MainActor
@Test func everyMarkOfTheWebIsInTheApp() {
    #expect(!brandNames.isEmpty)
    #expect(brandNames.filter { brandPicture($0) == nil } == [])
}
