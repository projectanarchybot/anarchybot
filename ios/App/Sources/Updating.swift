// What there is newer than this app: what the store of Apple has, which says whether it can be got now, and
// what the server keeps for its apps, which says what changed and whether it knows of a later version.
import AnarchyShared
import Foundation
import Observation

@MainActor @Observable
final class Updating {
    let mine = Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? ""
    private(set) var store: StoreApp?
    private(set) var offer: ServerOffer?
    /// While it is asked, there is nothing to get yet.
    private(set) var looking = false

    /// A copy got by TestFlight, where the newer one comes from too.
    private let trial = Bundle.main.appStoreReceiptURL?.lastPathComponent == "sandboxReceipt"

    /// The version the store has for whoever taps the button.
    var newer: String? {
        guard let found = store?.version, isNewer(found, than: mine) else { return nil }
        return found
    }

    /// Where the newer app is got. Nothing while the app is in neither place.
    var way: URL? {
        URL(string: trial ? "itms-beta://" : store?.page ?? "")
    }

    /// Asked only when a screen that shows it comes: nothing of it is done as the app opens.
    func look(_ session: Session?) async {
        looking = true
        defer { looking = false }
        let found = await lookUpStore(
            bundle: Bundle.main.bundleIdentifier ?? "", country: Locale.current.region?.identifier)
        // Without network what was found before is still so.
        store = found ?? store
        offer = await session?.offer() ?? offer
    }
}
