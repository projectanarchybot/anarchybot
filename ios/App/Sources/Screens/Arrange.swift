// What a long press on a line of the list offers: its place, its notices, its folder and out of sight, as
// web/src/shell/Arrange.svelte.
import AnarchyShared
import SwiftUI

struct ArrangeChoices: View {
    @Environment(\.words) private var words
    let graph: Graph
    let team: TeamState
    let line: Movable
    let pinned: Set<String>
    let mute: () -> Void
    let keep: () -> Void

    var body: some View {
        let order = team.arranged
        ForEach(line.moves(pinned: pinned), id: \.move) { spot in
            Button(name(spot.move)) {
                write(.arrange(line.kind.rawValue, line.id, pinned: spot.pinned, before: spot.before))
            }
        }
        if let conversation = line.conversationId {
            let marked = order.unread.contains(conversation)
            Button(marked ? words.arrange_seen : words.arrange_unread) {
                write(.arrange("unread", conversation, pinned: !marked))
            }
        }
        if order.muted.contains(where: { $0.id == line.id && ($0.until ?? .max) > now() }) {
            Button(words.contacts_unmute) { write(.mute(line.kind.rawValue, line.id)) }
        } else {
            Button(words.contacts_mute, action: mute)
        }
        if line.kind == .bot {
            if team.workspace?.folders.isEmpty == false { Button(words.contacts_keep, action: keep) }
            if !team.watches {
                Button(words.teamCare_hide) { write(.hide([line.id], hidden: true)) }
            }
        }
    }

    private func name(_ move: Movable.Move) -> String {
        switch move {
        case .pin: words.arrange_pin
        case .unpin: words.arrange_unpin
        case .up: words.board_up
        case .down: words.board_down
        }
    }

    private func write(_ command: Command) {
        graph.tell { $0.write(command) }
    }
}

struct MuteSheet: View {
    @Environment(\.words) private var words
    @Environment(\.dismiss) private var dismiss
    let graph: Graph
    let line: Movable
    @State private var lasting = "today"

    var body: some View {
        SheetBox(title: words.contacts_muteTitle(line.name)) {
            Segmented(
                name: words.contacts_lasting,
                options: [
                    (value: "hour", text: words.contacts_hour), (value: "today", text: words.contacts_today),
                    (value: "always", text: words.contacts_always),
                ], chosen: lasting
            ) { lasting = $0 }
            Note(words.contacts_stillAsks)
        } foot: {
            Submit(text: words.contacts_mute) {
                let command = Command.mute(line.kind.rawValue, line.id, lasting: lasting)
                graph.tell { $0.write(command) }
                dismiss()
            }
        }
    }
}

/// Where a bot or a conversation is kept: `move` is told the folder chosen, or nothing for none.
struct KeepIn: View {
    @Environment(\.words) private var words
    @Environment(\.dismiss) private var dismiss
    let team: TeamState
    let move: (String?) -> Void
    @State private var chosen: String?

    init(team: TeamState, current: String?, move: @escaping (String?) -> Void) {
        self.team = team
        self.move = move
        _chosen = State(initialValue: current)
    }

    var body: some View {
        SheetBox(title: words.folders_keepIn) {
            FolderOptions(folders: team.workspace?.folders ?? [], chosen: chosen) { chosen = $0 }
        } foot: {
            Submit(text: words.form_save) {
                move(chosen)
                dismiss()
            }
        }
    }
}

/// None, or one of the folders.
struct FolderOptions: View {
    @Environment(\.words) private var words
    let folders: [Folder]
    let chosen: String?
    let choose: (String?) -> Void

    var body: some View {
        OptionRow(text: words.folders_none, on: chosen == nil) { choose(nil) }
        ForEach(folders) { folder in
            OptionRow(text: folder.name, on: chosen == folder.id) { choose(folder.id) }
        }
    }
}
