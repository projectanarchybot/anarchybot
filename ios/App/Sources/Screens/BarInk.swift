// The colour of the clock and the signs of the system over a picture or a menu that is not of the theme's colour.
// SwiftUI gives no say on them where there is no bar: a window of its own has it, and is never touched.
import SwiftUI
import UIKit

private final class Inked: UIViewController {
    var style = UIStatusBarStyle.default {
        didSet { setNeedsStatusBarAppearanceUpdate() }
    }

    override var preferredStatusBarStyle: UIStatusBarStyle { style }
}

@MainActor
private final class ClockBar {
    static let shared = ClockBar()

    private var window: UIWindow?
    private var owner: UUID?

    func show(_ style: UIStatusBarStyle?, for asking: UUID) {
        guard let style else { return leave(asking) }
        owner = asking
        if window == nil {
            let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
            guard let scene = scenes.first else { return }
            let made = UIWindow(windowScene: scene)
            made.windowLevel = .normal + 1
            made.isUserInteractionEnabled = false
            made.accessibilityElementsHidden = true
            made.rootViewController = Inked()
            made.isHidden = false
            window = made
        }
        (window?.rootViewController as? Inked)?.style = style
    }

    /// Only who asked last takes it away: the next screen may have asked before this one left.
    func leave(_ asking: UUID) {
        guard owner == asking else { return }
        owner = nil
        window?.isHidden = true
        window = nil
    }
}

private struct BarInked: ViewModifier {
    let style: UIStatusBarStyle?
    @State private var asking = UUID()

    func body(content: Content) -> some View {
        content
            .onAppear { ClockBar.shared.show(style, for: asking) }
            .onChange(of: style) { ClockBar.shared.show(style, for: asking) }
            .onDisappear { ClockBar.shared.leave(asking) }
    }
}

extension View {
    /// Nothing leaves the clock of the system as the theme has it.
    func barInk(_ style: UIStatusBarStyle?) -> some View {
        modifier(BarInked(style: style))
    }
}
