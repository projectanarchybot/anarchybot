// Asking who holds the device, which the app and what is shared to it do the same way.
import Foundation
import LocalAuthentication

private let policy = LAPolicy.deviceOwnerAuthentication
private let lockKept = "lock"

/// With no lock on the device there is nothing to ask for.
func canLock() -> Bool {
    LAContext().canEvaluatePolicy(policy, error: nil)
}

func askWhoHolds(_ reason: String, _ shown: @escaping @MainActor @Sendable () -> Void) {
    LAContext().evaluatePolicy(policy, localizedReason: reason) { @Sendable passed, _ in
        if passed { Task { @MainActor in shown() } }
    }
}

/// The choice of the app, where what is shared to it can read it.
func keepLockForShare(_ on: Bool) {
    UserDefaults(suiteName: appGroup)?.set(on, forKey: lockKept)
}

/// Until the app says otherwise, it is taken as chosen.
var lockedForShare: Bool {
    UserDefaults(suiteName: appGroup)?.object(forKey: lockKept) as? Bool ?? true
}
