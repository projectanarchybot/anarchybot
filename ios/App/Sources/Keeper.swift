// The server the app is in and the cookie of the entry, in the keychain: only on this device, and only once it
// has been unlocked after starting.
import AnarchyShared
import Foundation
import Security

private let entry: [String: Any] = [
    kSecClass as String: kSecClassGenericPassword, kSecAttrService as String: "anarchy-entry",
]
private let launched = "launched"

enum Keeper {
    static func server() -> Server? {
        // The keychain outlives the app: what an app taken off the device had kept is not used by the next.
        if !UserDefaults.standard.bool(forKey: launched) {
            forget()
            UserDefaults.standard.set(true, forKey: launched)
        }
        var found: CFTypeRef?
        let wanted = entry.merging([kSecReturnData as String: true]) { _, ours in ours }
        guard SecItemCopyMatching(wanted as CFDictionary, &found) == errSecSuccess, let data = found as? Data else {
            return nil
        }
        return try? JSONDecoder().decode(Server.self, from: data)
    }

    static func keep(_ server: Server) {
        guard let data = try? JSONEncoder().encode(server) else { return }
        forget()
        let kept = entry.merging([
            kSecValueData as String: data,
            kSecAttrAccessible as String: kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly,
        ]) { _, ours in ours }
        SecItemAdd(kept as CFDictionary, nil)
    }

    static func forget() {
        SecItemDelete(entry as CFDictionary)
    }
}
