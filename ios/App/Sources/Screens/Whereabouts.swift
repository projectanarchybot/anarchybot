// A bot asked where the person is, as the Android Whereabouts.kt: refused, or told once, as exact as asked.
import AnarchyShared
import CoreLocation
import SwiftUI

struct Whereabouts: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let graph: Graph
    let approval: Approval
    let sent: Bool
    let refuse: () -> Void
    @State private var finder: Finder?
    @State private var failed = ""
    /// Only a refused permission is undone in the settings: a place that did not come is not.
    @State private var denied = false

    var body: some View {
        if denied {
            Refused(text: failed)
        } else {
            Failure(text: failed)
        }
        HStack(spacing: 8) {
            PillButton(text: pages.location_no, wide: true, action: refuse)
                .accessibilityIdentifier("refuse")
            PillButton(text: pages.location_once, fill: .strong, wide: true, action: tell)
                .accessibilityIdentifier("allow")
                .disabled(finder != nil)
        }
        .disabled(sent)
    }

    /// The system asks for the leave at this moment, the first time.
    private func tell() {
        failed = ""
        denied = false
        let made = Finder()
        finder = made
        Task {
            if let found = await made.find() {
                let asked = approval.command ?? "city"
                failed = await graph.refused(
                    .shareLocation(
                        approval.id, latitude: rounded(found.latitude, for: asked),
                        longitude: rounded(found.longitude, for: asked)))
            } else {
                denied = made.denied
                failed = words.app_whereRefused
            }
            finder = nil
        }
    }
}

/// One asking of where the device is; nothing when the person or the system did not let it be seen.
@MainActor
private final class Finder: NSObject, @preconcurrency CLLocationManagerDelegate {
    private let manager = CLLocationManager()
    private var waiting: CheckedContinuation<CLLocationCoordinate2D?, Never>?

    var denied: Bool { [.denied, .restricted].contains(manager.authorizationStatus) }

    func find() async -> CLLocationCoordinate2D? {
        await withCheckedContinuation { waiting in
            self.waiting = waiting
            // Told at once how the leave stands.
            manager.delegate = self
        }
    }

    func locationManagerDidChangeAuthorization(_ manager: CLLocationManager) {
        guard waiting != nil else { return }
        switch manager.authorizationStatus {
        case .notDetermined: manager.requestWhenInUseAuthorization()
        case .authorizedAlways, .authorizedWhenInUse: manager.requestLocation()
        default: end(nil)
        }
    }

    func locationManager(_: CLLocationManager, didUpdateLocations locations: [CLLocation]) {
        end(locations.last?.coordinate)
    }

    func locationManager(_: CLLocationManager, didFailWithError _: any Error) {
        end(nil)
    }

    private func end(_ found: CLLocationCoordinate2D?) {
        waiting?.resume(returning: found)
        waiting = nil
    }
}
