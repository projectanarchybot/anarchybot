// The server the app is in with the cookie of the entry, and the token of the account, in the keychain: only on
// this device, only once it has been unlocked after starting, and shared with the widgets.
import AnarchyShared
import Foundation
import Security

private func item(_ service: String) -> [String: Any] {
    [
        kSecClass as String: kSecClassGenericPassword, kSecAttrService as String: service,
        kSecAttrAccessGroup as String: appGroup,
    ]
}

private let entry = "anarchy-entry"
private let account = "anarchy-account"
private let launched = "launched"

enum Keeper {
    static func server() -> Server? {
        // The keychain outlives the app: what an app taken off the device had kept is not used by the next.
        if !UserDefaults.standard.bool(forKey: launched) {
            forget()
            UserDefaults.standard.set(true, forKey: launched)
        }
        return read(entry)
    }

    /// As it is, for the widgets: only the app knows whether it was just installed.
    static func kept() -> Server? { read(entry) }

    static func keep(_ server: Server) {
        write(server, entry)
    }

    static func forget() {
        SecItemDelete(item(entry) as CFDictionary)
        SecItemDelete(item(account) as CFDictionary)
    }

    private static func read<Held: Decodable>(_ service: String) -> Held? {
        var found: CFTypeRef?
        let wanted = item(service).merging([kSecReturnData as String: true]) { _, ours in ours }
        guard SecItemCopyMatching(wanted as CFDictionary, &found) == errSecSuccess, let data = found as? Data else {
            return nil
        }
        return try? JSONDecoder().decode(Held.self, from: data)
    }

    /// Nothing takes what was there away.
    private static func write<Held: Encodable>(_ value: Held?, _ service: String) {
        SecItemDelete(item(service) as CFDictionary)
        guard let value, let data = try? JSONEncoder().encode(value) else { return }
        let kept = item(service).merging([
            kSecValueData as String: data,
            kSecAttrAccessible as String: kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly,
        ]) { _, ours in ours }
        SecItemAdd(kept as CFDictionary, nil)
    }

    /// The account, as who comes in by it keeps it.
    struct Safe: Vault {
        func signed() -> Signed? { read(account) }
        func sign(_ signed: Signed?) { write(signed, account) }
    }
}
