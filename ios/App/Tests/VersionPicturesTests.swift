// The screens and the card of the versions, in the light, in the dark and with the largest letters. No server
// of the tests is older or newer than the app, so they are drawn with what such a server would say.
import AnarchyShared
import SwiftUI
import XCTest

@testable import Anarchy

final class VersionPicturesTests: XCTestCase {
    @MainActor
    func testTheVersionsAreDrawn() throws {
        try draw("versao-app-antigo") {
            AppOldScreen(looking: false, found: true, update: {}, again: {})
        }
        try draw("versao-app-sem-loja") {
            AppOldScreen(looking: false, found: false, update: {}, again: {})
        }
        try draw("versao-servidor-antigo") {
            ServerOldScreen(name: "Casa", owner: true, updating: false, asked: nil, update: {})
        }
        try draw("versao-servidor-ocupado") {
            ServerOldScreen(name: "Casa", owner: true, updating: false, asked: 409, update: {})
        }
        try draw("versao-servidor-de-outra-pessoa") {
            ServerOldScreen(name: nil, owner: false, updating: false, asked: nil, update: {})
        }
        try draw("versao-cartao") {
            VersionCard(mine: "1.4.2", newer: "1.5.0", server: "1.5.0", upToDate: true, changes: {}, update: {})
                .padding(16)
        }
    }

    @MainActor
    private func draw(_ name: String, @ViewBuilder _ shown: () -> some View) throws {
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
}
