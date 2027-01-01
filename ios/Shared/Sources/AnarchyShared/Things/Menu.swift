// Which apps the menu holds, as `inBar` and `menuOf` of web/src/lib/apps.ts: chosen on the page of apps and
// kept by the server for the person.

/// What stays at the ends of the menu whatever is chosen.
private let home = "inicio"
private let allApps = "apps"

/// The apps there are with the mode on screen, in the order of the web.
public func appsFor(advanced: Bool) -> [String] {
    appOrder.filter { advanced || appLooks[$0]?.advanced != true }
}

/// The menu. `chosen` is empty before the person chose; with `conversas` in it, it keeps their order.
public func inBar(advanced: Bool, chosen: [String]) -> [String] {
    let held = appsFor(advanced: advanced).filter { key in
        guard let look = appLooks[key] else { return false }
        return look.group == "fixed" || (chosen.isEmpty ? look.starts : chosen.contains(key))
    }
    guard chosen.contains("conversas") else { return held }
    func rank(_ key: String) -> Int {
        switch key {
        case home: -1
        case allApps: chosen.count
        default: chosen.firstIndex(of: key) ?? 0
        }
    }
    return held.sorted { rank($0) < rank($1) }
}

/// The apps of the menu that can be moved, whether or not they are in view now.
public func menuOf(_ chosen: [String]) -> [String] {
    inBar(advanced: true, chosen: chosen).filter { $0 != home && $0 != allApps }
}

/// Where an app taken into the menu goes: before the first one the list of all has after it.
public func placeInMenu(_ key: String, chosen: [String]) -> String? {
    guard let place = appOrder.firstIndex(of: key) else { return nil }
    return menuOf(chosen).first { (appOrder.firstIndex(of: $0) ?? 0) > place }
}
