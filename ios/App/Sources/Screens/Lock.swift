// The screen closed until the person shows who they are, by the face, the finger or the code of the device. It
// closes the screen only: the entry in the server stays as it is.
import AnarchyShared
import LocalAuthentication
import SwiftUI

private let policy = LAPolicy.deviceOwnerAuthentication

/// With no lock on the device there is nothing to ask for.
func canLock() -> Bool {
    LAContext().canEvaluatePolicy(policy, error: nil)
}

/// A window of its own over the screen, so that what was open under it, sheets too, is out of reach and stays.
@MainActor
final class LockCover {
    static let shared = LockCover()
    private var window: UIWindow?

    func follow(_ graph: Graph) {
        guard graph.locked else {
            window?.isHidden = true
            window = nil
            return
        }
        let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
        guard window == nil, let scene = scenes.first else { return }
        let screen = UIHostingController(rootView: LockScreen(graph: graph))
        screen.view.accessibilityViewIsModal = true
        let made = UIWindow(windowScene: scene)
        made.windowLevel = .alert + 1
        made.rootViewController = screen
        made.makeKeyAndVisible()
        window = made
    }
}

private struct LockScreen: View {
    let graph: Graph

    var body: some View {
        let words = graph.words
        VStack(spacing: 20) {
            Mark(size: 72)
            Title(words.app_lockTitle, size: Letters.s18)
            PillButton(text: words.app_lock, fill: .strong) { ask() }
                .accessibilityIdentifier("unlock")
        }
        .padding(32)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(Tint.window)
        .foregroundStyle(Tint.ink)
        .preferredColorScheme(graph.choices.theme == "dark" ? .dark : graph.choices.theme == "light" ? .light : nil)
        // Asked once by itself; after that, only when the person presses, so that leaving stays possible.
        .task { ask() }
    }

    private func ask() {
        guard canLock() else { return graph.unlock() }
        let graph = graph
        LAContext().evaluatePolicy(policy, localizedReason: graph.words.app_lockTitle) { @Sendable shown, _ in
            if shown { Task { @MainActor in graph.unlock() } }
        }
    }
}
