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
    await withServer { looks in _ = await looks.now(shown) }
}

/// Does something with the server of the app, over a session that is open only meanwhile.
func withServer(_ run: @escaping @Sendable @TeamActor (Looks) async -> Void) async {
    guard let shelf, let server = Keeper.kept() else { return }
    let door = await Door(device: deviceName)
    await over(door, server, shelf, run)
}

@TeamActor
private func over(_ door: Door, _ server: Server, _ shelf: Shelf, _ run: @TeamActor (Looks) async -> Void) async {
    let session = Session(door: door, server: server, store: Unkept(), zone: TimeZone.current.identifier)
    await run(Looks(session: session, shelf: shelf))
}
