// swift-tools-version: 6.2
// What the iPhone app has that asks nothing of Apple: the contract, the connection, the cache and the
// words. It is built and tried on Linux as well, on nearly every push.
import PackageDescription

let package = Package(
    name: "AnarchyShared",
    platforms: [.iOS(.v17), .macOS(.v14)],
    products: [.library(name: "AnarchyShared", targets: ["AnarchyShared"])],
    targets: [
        // Apple has the SQLite of the system as a module of its own; Linux only has its header.
        .systemLibrary(name: "CSQLite"),
        .target(name: "AnarchyShared", dependencies: [.target(name: "CSQLite", condition: .when(platforms: [.linux]))]),
        .testTarget(name: "AnarchySharedTests", dependencies: ["AnarchyShared"]),
    ]
)
