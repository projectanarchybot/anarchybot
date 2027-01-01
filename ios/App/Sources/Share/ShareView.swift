// What came from another app, and what to do with it (web/src/share/ShareSheet.svelte). Nothing is sent before
// the person presses.
import AnarchyShared
import SwiftUI

/// What was handed over: the names of the files with their sizes, the words, and why something was left out.
struct Came {
    struct File: Identifiable {
        let id: Int
        let name: String
        let bytes: Int64
    }

    var files: [File] = []
    var text = ""
    var refused: String?

    var something: Bool { !files.isEmpty || !text.isEmpty }
}

struct ShareView: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let team: TeamState
    let came: Came
    var busy = false
    /// How the sending ended, once it did.
    var ended = ""
    let send: (ShareChoice, ShareTarget?, String) -> Void
    let close: () -> Void
    @State var chosen = ShareChoice.decide
    @State var into = ""
    @State var note = ""
    @State var picking = false

    /// Who reads it and decides: the assistant, or else the first bot there is.
    private var helper: Agent? { team.bots.first }

    private var choices: [ShareChoice] {
        guard !team.watches else { return [] }
        let bot: [ShareChoice] = helper == nil ? [] : [.decide, .task]
        return bot + (shareTargets(team).isEmpty ? [] : [.put]) + [.keep]
    }

    var body: some View {
        let choices = choices
        let choice = choices.contains(chosen) ? chosen : choices.first
        let targets = shareTargets(team)
        let target = targets.first { $0.id == into } ?? targets.first
        VStack(spacing: 0) {
            HStack {
                Title(words.share_title, size: Letters.s18).frame(maxWidth: .infinity, alignment: .leading)
                IconButton(art: Icons.x, label: pages.shelf_close, size: 44, action: close)
            }
            .padding(EdgeInsets(top: 12, leading: 20, bottom: 0, trailing: 12))
            ScrollView {
                VStack(alignment: .leading, spacing: 12) {
                    what
                    if !ended.isEmpty {
                        Text(ended).letters()
                            .onAppear { AccessibilityNotification.Announcement(ended).post() }
                    } else if team.watches {
                        Failure(text: words.refusal["role"] ?? "")
                    } else {
                        if helper == nil { noBot }
                        ForEach(choices, id: \.self) { one in
                            doing(one, on: one == choice)
                        }
                        if choice == .put {
                            PillButton(text: target?.name ?? "", wide: true) { picking = true }
                                .accessibilityIdentifier("into")
                        }
                        if choice != .keep { PillField(hint: words.share_note, text: $note, lines: 6) }
                    }
                }
                .padding(20)
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .scrollDismissesKeyboard(.interactively)
            if ended.isEmpty, let choice {
                Submit(text: choice == .keep ? pages.things_keep : words.send) {
                    send(choice, choice == .put ? target : nil, choice == .keep ? "" : note)
                }
                .disabled(busy || !came.something)
                .accessibilityIdentifier("shareSend")
                .padding(.horizontal, 20)
                .padding(.bottom, 20)
            }
        }
        .background(Tint.panel)
        .foregroundStyle(Tint.ink)
        .sheet(isPresented: $picking) {
            ChoiceSheet(
                title: words.share_which, choices: targets.map { one in Choice(name: one.name) { into = one.id } })
        }
    }

    @ViewBuilder
    private var what: some View {
        ForEach(came.files) { file in
            HStack(spacing: 12) {
                Icon(art: Icons.fileText, ink: Tint.yellow, size: 44, lit: true)
                VStack(alignment: .leading, spacing: 2) {
                    Text(file.name).letters(Letters.s15, .semibold).lineLimit(1)
                    Note(words.fileSize(file.bytes))
                }
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 8)
            .frame(maxWidth: .infinity, minHeight: 76, alignment: .leading)
            .background(Tint.field, in: RoundedRectangle(cornerRadius: 22))
            .accessibilityElement(children: .combine)
        }
        if !came.text.isEmpty {
            Text(verbatim: came.text).letters().lineLimit(4)
                .padding(.horizontal, 16)
                .padding(.vertical, 12)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(Tint.field, in: RoundedRectangle(cornerRadius: 22))
        }
        if let refused = came.refused { Failure(text: words.refusal[refused] ?? refused) }
        if !came.something { Text(words.share_empty).letters().foregroundStyle(Tint.muted) }
    }

    private var noBot: some View {
        Card {
            Text(words.noBot_title).letters(Letters.s18, .semibold)
            Text(words.noBot_note).letters(Letters.s15).foregroundStyle(Tint.muted)
        }
    }

    /// One of the things that can be done with what came, with what it means under its name.
    private func doing(_ choice: ShareChoice, on: Bool) -> some View {
        let shown: (art: Art, tone: Color, name: String, detail: String) =
            switch choice {
            case .decide:
                (Icons.sparkle, Tint.violet, words.share_decides(helper?.name ?? ""), words.share_decidesDetail)
            case .task: (Icons.listChecks, Tint.green, words.share_task, words.share_taskDetail)
            case .put: (Icons.messageCircle, Tint.blue, words.share_put, words.share_putDetail)
            case .keep: (Icons.folder, Tint.blue, words.app_shareKeep, words.app_shareKeepDetail)
            }
        return Button {
            chosen = choice
        } label: {
            HStack(spacing: 12) {
                Icon(art: shown.art, ink: shown.tone, size: 40, lit: true)
                VStack(alignment: .leading, spacing: 2) {
                    Text(shown.name).letters(Letters.s15, .semibold)
                    Note(shown.detail)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                if on { Icon(art: Icons.check, ink: Tint.blueInk, size: 20) }
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 8)
            .frame(minHeight: 68)
            .overlay(RoundedRectangle(cornerRadius: 22).strokeBorder(on ? Tint.blue : Tint.line, lineWidth: on ? 2 : 1))
            .contentShape(RoundedRectangle(cornerRadius: 22))
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(on ? .isSelected : [])
    }
}
