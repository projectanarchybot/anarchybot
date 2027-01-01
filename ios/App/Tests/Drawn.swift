// A view drawn as a screen shows it, and kept with what the run leaves to be looked at.
import AnarchyShared
import SwiftUI
import XCTest

@testable import Anarchy

extension XCTestCase {
    /// A screen of a phone in the light, in the dark and with the largest letters.
    @MainActor
    func draw(_ name: String, @ViewBuilder _ shown: () -> some View) throws {
        let looks: [(String, Bool, DynamicTypeSize)] = [
            ("claro", false, .large), ("escuro", true, .large), ("letra-maxima", false, .accessibility5),
        ]
        for (look, dark, letters) in looks {
            let view = shown()
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .background(Tint.window)
                .foregroundStyle(Tint.ink)
                .environment(\.words, words(for: "pt"))
                .environment(\.pages, pageWords(for: "pt"))
                .dynamicTypeSize(letters)
            try keep(view, CGSize(width: 390, height: 844), dark: dark, as: "\(name)-\(look)")
        }
    }

    /// In a window, where what scrolls is drawn too.
    @MainActor
    func keep(_ view: some View, _ size: CGSize, dark: Bool, as name: String) throws {
        let screens = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
        let screen = try XCTUnwrap(screens.first, "the app of the tests is on no screen")
        let host = UIHostingController(rootView: view.ignoresSafeArea())
        host.overrideUserInterfaceStyle = dark ? .dark : .light
        let window = UIWindow(windowScene: screen)
        window.frame = CGRect(origin: .zero, size: size)
        window.rootViewController = host
        window.isHidden = false
        window.layoutIfNeeded()
        let picture = UIGraphicsImageRenderer(size: size).image { _ in
            XCTAssertTrue(window.drawHierarchy(in: window.bounds, afterScreenUpdates: true))
        }
        let kept = XCTAttachment(image: picture)
        kept.name = name
        kept.lifetime = .keepAlways
        add(kept)
        window.isHidden = true
    }
}
