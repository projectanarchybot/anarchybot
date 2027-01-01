// The versions of this app and of the server, as drawn: the card of the settings, the window of what changed,
// and the two screens that stand in for the app when the two no longer understand each other.
import AnarchyShared
import SwiftUI

/// How long a server may take to come back updated before the person is told it did not.
private let serverWait = Duration.seconds(300)

private let accepted = 202
private let unauthorized = 401
private let forbidden = 403
private let conflict = 409

/// The card "Versão" of the settings.
struct VersionSection: View {
    @Environment(\.openURL) var open
    @Environment(\.locale) var locale
    let graph: Graph
    @State var reading = false

    var body: some View {
        let updating = graph.updating
        let offer = updating.offer
        // What changed is said by the server, of its own version: only when that is the one the store has.
        let notes =
            offer?.version == updating.newer ? offer?.notes(in: locale.identifier) ?? [] : []
        VersionCard(
            mine: updating.mine, newer: updating.newer, server: graph.team.serverVersion,
            upToDate: offer != nil && offer?.newer == nil, changes: notes.isEmpty ? nil : { reading = true },
            update: { if let way = updating.way { open(way) } }
        )
        .task(id: graph.team.serverVersion) { await updating.look(graph.session) }
        .sheet(isPresented: $reading) {
            ChangesSheet(version: updating.newer ?? "", notes: notes) {
                if let way = updating.way { open(way) }
            }
        }
    }
}

struct VersionCard: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let mine: String
    /// The version that can be got now.
    let newer: String?
    /// The version of the server, as it said on coming in.
    let server: String?
    /// Only when the server told that it knows of no later one.
    let upToDate: Bool
    /// Opens what changed, when there is something to say.
    let changes: (() -> Void)?
    let update: () -> Void

    var body: some View {
        Card {
            Title(words.app_version_title, size: Letters.s16)
            VStack(alignment: .leading, spacing: 2) {
                Text(words.app_version_thisApp).letters(Letters.s15, .medium)
                Text(
                    [pages.general_version(mine), newer.map { words.app_version_ready($0) }].compactMap { $0 }
                        .joined(separator: ". ")
                )
                .letters(Letters.s13).foregroundStyle(Tint.muted)
                if let changes {
                    Button(action: changes) {
                        Text(pages.general_changed)
                            .letters(Letters.s13, .medium)
                            .foregroundStyle(Tint.blueInk)
                            .frame(minHeight: 44, alignment: .leading)
                            .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                }
            }
            if newer != nil {
                PillButton(text: words.app_version_update, fill: .strong, wide: true, action: update)
                    .accessibilityIdentifier("updateApp")
            }
            if let server {
                Tint.line.frame(height: 1).accessibilityHidden(true)
                HStack(spacing: 12) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(words.app_version_server).letters(Letters.s15, .medium)
                        Text(pages.general_version(server)).letters(Letters.s13).foregroundStyle(Tint.muted)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .accessibilityElement(children: .combine)
                    if upToDate { Tag(pages.general_upToDate, dot: Tint.green) }
                }
            }
        }
        .accessibilityIdentifier("versions")
    }
}

/// The drawing and the colour of each thing a release says it brought, as ChangesDialog.svelte.
private func drawn(_ icon: String) -> (art: Art, ink: Color) {
    switch icon {
    case "bell": (Icons.bell, Tint.orange)
    case "calendar": (Icons.calendar, Tint.red)
    case "chat": (Icons.messageCircle, Tint.blue)
    case "clock": (Icons.clock, Tint.blue)
    case "file": (Icons.fileText, Tint.orange)
    case "folder": (Icons.folder, Tint.yellow)
    case "globe": (Icons.globe, Tint.blue)
    case "image": (Icons.image, Tint.pink)
    case "lock": (Icons.lock, Tint.green)
    case "mail": (Icons.mail, Tint.blue)
    case "mic": (Icons.mic, Tint.violet)
    case "phone": (Icons.phone, Tint.green)
    case "shield": (Icons.shield, Tint.green)
    case "users": (Icons.users, Tint.violet)
    default: (Icons.sparkle, Tint.violet)
    }
}

private struct ChangesSheet: View {
    @Environment(\.pages) var pages
    @Environment(\.dismiss) var dismiss
    let version: String
    let notes: [ChangeNote]
    let update: () -> Void

    var body: some View {
        SheetBox(title: pages.general_changedIn(version)) {
            ForEach(Array(notes.enumerated()), id: \.offset) { _, note in
                let look = drawn(note.icon)
                HStack(alignment: .top, spacing: 12) {
                    Icon(art: look.art, ink: look.ink, size: 32)
                    VStack(alignment: .leading, spacing: 2) {
                        Text(note.title).letters(Letters.s15, .semibold)
                        Text(note.text).letters(Letters.s13).foregroundStyle(Tint.muted)
                    }
                }
                .accessibilityElement(children: .combine)
            }
        } foot: {
            VStack(spacing: 8) {
                Submit(text: pages.general_update) {
                    dismiss()
                    update()
                }
                PillButton(text: pages.general_notNow, fill: .quiet, wide: true) { dismiss() }
            }
        }
    }
}

/// A screen that is all there is to do: what is wrong, and at its foot the way out.
private struct WholeScreen<Foot: View>: View {
    let art: Art
    let ink: Color
    let title: String
    let text: String
    @ViewBuilder let foot: Foot

    var body: some View {
        VStack(spacing: 12) {
            // Large letters scroll: the buttons below stay where the finger is.
            GeometryReader { room in
                ScrollView {
                    VStack(spacing: 16) {
                        Icon(art: art, ink: ink, size: 72)
                        Title(title, size: Letters.s22).multilineTextAlignment(.center)
                        Text(text).letters(Letters.s16).foregroundStyle(Tint.muted).multilineTextAlignment(.center)
                    }
                    .frame(maxWidth: .infinity, minHeight: room.size.height)
                }
                .scrollBounceBehavior(.basedOnSize)
            }
            foot
        }
        .padding(24)
    }
}

/// "Atualize o app".
struct AppOld: View {
    @Environment(\.openURL) var open
    let graph: Graph

    var body: some View {
        let updating = graph.updating
        AppOldScreen(
            looking: updating.looking, found: updating.way != nil,
            update: { if let way = updating.way { open(way) } },
            again: { Task { await updating.look(graph.session) } }
        )
        .task { await updating.look(graph.session) }
    }
}

struct AppOldScreen: View {
    @Environment(\.words) var words
    let looking: Bool
    /// Whether there is a place to get the newer app from.
    let found: Bool
    let update: () -> Void
    let again: () -> Void

    var body: some View {
        WholeScreen(
            art: Icons.smartphone, ink: Tint.blue, title: words.app_version_appOldTitle,
            text: words.app_version_appOldText
        ) {
            VStack(spacing: 14) {
                if found || looking {
                    PillButton(text: words.app_version_update, fill: .strong, wide: true, action: update)
                        .disabled(!found)
                        .accessibilityIdentifier("updateApp")
                } else {
                    // The store said nothing: without network, or a copy that did not come from it.
                    Text(words.app_watch_sameWay).letters(Letters.s13).foregroundStyle(Tint.muted)
                        .multilineTextAlignment(.center)
                    PillButton(text: words.app_version_again, wide: true, action: again)
                }
            }
        }
    }
}

/// "Atualize o servidor", with who looks after it able to do so from here.
struct ServerOld: View {
    let graph: Graph
    let name: String?
    /// What the server answered, or `-1` when it never got there.
    @State var asked: Int?
    @State var asking = false
    @State var late = false

    var body: some View {
        ServerOldScreen(
            name: name, owner: graph.team.owns,
            updating: asking || (asked == accepted && !late), asked: asking ? nil : asked,
            update: ask
        )
        .task(id: asked) {
            guard asked == accepted, (try? await Task.sleep(for: serverWait)) != nil else { return }
            late = true
        }
    }

    private func ask() {
        guard let session = graph.session else { return }
        asking = true
        late = false
        asked = nil
        Task {
            asked = await session.askUpdate() ?? -1
            asking = false
        }
    }
}

struct ServerOldScreen: View {
    @Environment(\.words) var words
    let name: String?
    /// Whether this may be who looks after the server.
    let owner: Bool
    let updating: Bool
    let asked: Int?
    let update: () -> Void

    var body: some View {
        WholeScreen(
            art: Icons.server, ink: Tint.orange, title: words.app_version_serverOldTitle,
            text: name.map { words.app_version_serverOldText($0) } ?? words.app_version_serverOldUnnamed
        ) {
            VStack(spacing: 14) {
                if !updating { Failure(text: failure) }
                if owner {
                    PillButton(
                        text: updating ? words.app_version_updatingServer : words.app_version_updateServer,
                        fill: .strong, wide: true, action: update
                    )
                    .disabled(updating)
                    .accessibilityIdentifier("updateServer")
                }
                Text(words.app_version_askCarer).letters(Letters.s13).foregroundStyle(Tint.muted)
                    .multilineTextAlignment(.center)
            }
        }
    }

    private var failure: String {
        switch asked {
        case nil: ""
        case unauthorized, forbidden: words.app_version_askCarer
        case conflict: words.app_version_serverBusy
        default: words.app_version_serverFailed
        }
    }
}
