// The settings this part has: who is in, the server, the versions, the look, the notices and leaving.
import AnarchyShared
import SwiftUI

struct Settings: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    @Environment(\.openURL) var open
    let graph: Graph
    @State var leaving = false
    @State var denied = false
    @State var lockMissing = false

    var body: some View {
        VStack(spacing: 0) {
            Header(title: words.settings)
            ScrollView {
                VStack(spacing: 14) {
                    who
                    server
                    VersionSection(graph: graph)
                    look
                    notices
                    lock
                    if !graph.team.owns { AccountCard(graph: graph) }
                    // The store asks for it inside the app too.
                    PillButton(text: pages.account_privacy, wide: true) {
                        if let url = URL(string: pages.account_privacyPage) { open(url) }
                    }
                    .accessibilityIdentifier("privacy")
                    leave
                }
                .padding(16)
            }
        }
    }

    private var who: some View {
        Card {
            Title(words.you, size: Letters.s16)
            Text(graph.team.myName.isEmpty ? words.owner : graph.team.myName).letters()
        }
    }

    private var server: some View {
        Card {
            Title(words.app_server, size: Letters.s16)
            Text(graph.session?.server.label ?? "").letters()
            if let email = Keeper.Safe().signed()?.email {
                Text(email).letters(Letters.s13).foregroundStyle(Tint.muted)
                    .accessibilityLabel(words.app_account_named(email))
            }
        }
    }

    private var look: some View {
        Card {
            Title(words.app_chooseLook, size: Letters.s16)
            said(words.settingsPage_groups["tema"] ?? "")
            choice(words.themes.pairs, graph.choices.theme) { graph.choices.theme = $0 }
            said(words.settingsPage_groups["idioma"] ?? "")
            choice(
                [(key: "pt-BR", value: words.app_portuguese), (key: "en", value: words.app_english)],
                graph.choices.language.hasPrefix("pt") ? "pt-BR" : "en"
            ) { graph.choices.chosenLanguage = $0 }
        }
    }

    private func said(_ text: String) -> some View {
        Text(text).letters(Letters.s13).foregroundStyle(Tint.muted)
    }

    /// One of a few, side by side; they go on to the next line when the letters are large.
    private func choice(
        _ options: [(key: String, value: String)], _ chosen: String, _ choose: @escaping (String) -> Void
    ) -> some View {
        Flow {
            ForEach(options, id: \.key) { key, label in
                PillButton(text: label, fill: key == chosen ? .strong : .outline, height: 44) { choose(key) }
                    .accessibilityAddTraits(key == chosen ? .isSelected : [])
            }
        }
    }

    private var notices: some View {
        Card {
            Title(words.app_notices, size: Letters.s16)
            Text(words.app_noticesWhenAllowed).letters().foregroundStyle(Tint.muted)
            if denied { Failure(text: words.app_noticesDenied) }
            SwitchLine(
                label: words.app_noticesTurnOn,
                on: Binding(
                    get: { graph.choices.notices },
                    set: { on in
                        guard on else {
                            graph.choices.notices = false
                            Notices.forget()
                            return
                        }
                        Task {
                            let allowed = await Notices.allowed()
                            graph.choices.notices = allowed
                            denied = !allowed
                        }
                    }))
        }
    }

    private var lock: some View {
        Card {
            Title(words.app_lockTitle, size: Letters.s16)
            if lockMissing { Failure(text: words.app_lockMissing) }
            SwitchLine(
                label: words.app_lock,
                on: Binding(
                    get: { graph.choices.lock },
                    set: { on in
                        lockMissing = on && !canLock()
                        if !lockMissing { graph.choices.lock = on }
                    }))
            Text(words.app_lockNote).letters(Letters.s13).foregroundStyle(Tint.muted)
        }
    }

    @ViewBuilder
    private var leave: some View {
        if leaving {
            Card(edge: Tint.red) {
                Title(words.app_leaveTitle, size: Letters.s16)
                Text(words.app_account_leaveText).letters().foregroundStyle(Tint.muted)
                PillButton(text: words.app_leave, fill: .strong, wide: true) { graph.leave() }
                    .accessibilityIdentifier("leaveNow")
                PillButton(text: words.cancel, wide: true) { leaving = false }
            }
        } else {
            PillButton(text: words.app_leave, wide: true) { leaving = true }
                .accessibilityIdentifier("leave")
        }
    }
}
