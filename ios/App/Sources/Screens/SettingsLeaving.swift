// The conversations of this person that leave by themselves, and the sound of what they recorded
// (web/src/settings/LeavingCard.svelte). Off until they turn it on.
import AnarchyShared
import SwiftUI

/// What turning each one on begins with: a year, and three months of sound.
private let firstMonths = 12
private let firstDays = 90

struct LeavingCard: View {
    @Environment(\.words) private var words
    @Environment(\.pages) private var pages
    let graph: Graph
    /// Without it, as in a sheet that says the name already.
    var titled = true
    @State var listing = false

    var body: some View {
        Card {
            if titled { Title(pages.settingsPage_groups["antigas"] ?? "", size: Letters.s16) }
            chats
            sound
        }
    }

    private var chats: some View {
        FromServer(graph: graph, answers: OldChats.self, command: .leaving(), field: "leaving") { leaving, change in
            SwitchLine(
                label: pages.leaving_title,
                on: Binding(
                    get: { leaving.months != nil },
                    set: { change([.leaveOld($0 ? firstMonths : nil)]) }),
                help: pages.leaving_note)
            if let months = leaving.months {
                Pick(name: pages.leaving_after, options: offered(pages.leaving_months), chosen: String(months)) {
                    change([.leaveOld(Int($0))])
                }
                next(leaving)
            }
        }
    }

    /// The day the next ones leave, and how many go on it: the others have their own day in the list.
    private func next(_ leaving: OldChats) -> some View {
        let first = leaving.conversations.first.map { said($0.on) }
        let count = leaving.conversations.filter { said($0.on) == first }.count
        return DetailRow(
            title: first.map { pages.leaving_leaves(count, $0) } ?? pages.leaving_none, detail: pages.leaving_warned
        ) {
            if first != nil {
                PillButton(text: pages.leaving_see, height: 44) { listing = true }
                    .accessibilityIdentifier("seeLeaving")
            }
        }
        .sheet(isPresented: $listing) { LeavingList(graph: graph) }
    }

    private var sound: some View {
        FromServer(graph: graph, answers: OwnData.self, command: .ownData(), field: "ownData") { own, change in
            SwitchLine(
                label: pages.leaving_audio,
                on: Binding(
                    get: { own.audioDays != nil },
                    set: { change([.setAudioDays($0 ? firstDays : nil)]) }),
                help: pages.leaving_audioNote)
            if let days = own.audioDays {
                Pick(name: pages.leaving_after, options: offered(pages.leaving_audioDays), chosen: String(days)) {
                    change([.setAudioDays(Int($0))])
                }
            }
        }
    }

    private func offered(_ table: WordTable<String>) -> [(value: String, text: String)] {
        table.pairs.map { (value: $0.key, text: $0.value) }
    }

    private func said(_ at: Int64) -> String {
        words.shortDay(Date(timeIntervalSince1970: Double(at) / 1000))
    }
}

private struct LeavingList: View {
    @Environment(\.words) private var words
    @Environment(\.pages) private var pages
    @Environment(\.dismiss) private var dismiss
    let graph: Graph

    var body: some View {
        SheetBox(title: pages.leaving_list) {
            FromServer(graph: graph, answers: OldChats.self, command: .leaving(), field: "leaving") { leaving, change in
                ForEach(leaving.conversations) { one in
                    let day = words.shortDay(Date(timeIntervalSince1970: Double(one.on) / 1000))
                    DetailRow(title: one.title, detail: pages.leaving_on(day)) {
                        PillButton(text: pages.leaving_keep, height: 44) { change([.keepOld(one.conversationId)]) }
                            .accessibilityLabel("\(pages.leaving_keep): \(one.title)")
                    }
                }
            }
            PillButton(text: words.close, fill: .quiet, wide: true) { dismiss() }
        }
    }
}
