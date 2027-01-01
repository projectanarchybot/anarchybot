// What the app and its widgets have in common.
import AnarchyShared
import Foundation
import UIKit

/// Also in both entitlements of project.yml.
let appGroup = "group.anarchy.app"

/// Where the widgets read from. Nothing without the group, which every build of the app has.
var shelf: Shelf? {
    FileManager.default.containerURL(forSecurityApplicationGroupIdentifier: appGroup)
        .map { Shelf(folder: $0.appendingPathComponent("widgets", isDirectory: true)) }
}

/// The server lists a device by it (crates/server/src/access.rs).
@MainActor var deviceName: String {
    "anarchy-ios (\(UIDevice.current.model); iOS \(UIDevice.current.systemVersion))"
}

/// Takes what was pressed and reads again what the widgets show, over a session of its own.
func lookAfresh(_ shown: Set<Glance>) async {
    guard let shelf, let server = Keeper.kept() else { return }
    let door = await Door(device: deviceName)
    await look(door, server, shelf, shown)
}

@TeamActor
private func look(_ door: Door, _ server: Server, _ shelf: Shelf, _ shown: Set<Glance>) async {
    let session = Session(door: door, server: server, store: Unkept(), zone: TimeZone.current.identifier)
    _ = await Looks(session: session, shelf: shelf).now(shown)
}
