// What the bots did for the person, with what can be taken back (web/src/deeds/DeedsCard.svelte): of one bot,
// or of all of them.
import AnarchyShared
import SwiftUI

private struct Day: Identifiable {
    let id: String
    var done: [BotDeed]
}

struct DeedsCard: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let graph: Graph
    /// Without one, of every bot, and one of them may be chosen in the filter.
    let id: String?
    @State var undoable = false
    @State var only: String?
    @State var filtering = false
    @State var failed = ""

    var body: some View {
        let deeds = graph.team.answer(Questions.deeds(id))
        TitledCard(art: Icons.history, tone: "violet", title: pages.deeds_title) {
            IconButton(art: Icons.funnel, label: pages.deeds_filter, size: 44, drawn: 17) { filtering = true }
                .accessibilityIdentifier("deedsFilter")
        } content: {
            Failure(text: failed)
            if let deeds {
                let shown = deeds.filter { (!undoable || $0.comesBack) && (only == nil || $0.agentId == only) }
                if shown.isEmpty { Note(pages.deeds_none) }
                ForEach(days(shown)) { day in
                    Heading(day.id)
                    ForEach(day.done) { row($0) }
                }
            }
        }
        // Asked again as the bots go on working.
        .task(id: graph.team.workspace) { graph.tell { $0.read(Questions.deeds(id)) } }
        .sheet(isPresented: $filtering) {
            ChoiceSheet(
                title: pages.deeds_filter,
                choices: [
                    Choice(name: pages.deeds_everything) {
                        undoable = false
                        only = nil
                    },
                    Choice(name: pages.deeds_undoable) { undoable = true },
                ] + (id == nil ? graph.team.bots.map { bot in Choice(name: bot.name) { only = bot.id } } : []))
        }
    }

    private func days(_ deeds: [BotDeed]) -> [Day] {
        deeds.reduce(into: []) { found, deed in
            let name = dayName(deed.at)
            if found.last?.id == name {
                found[found.count - 1].done.append(deed)
            } else {
                found.append(Day(id: name, done: [deed]))
            }
        }
    }

    private func dayName(_ at: Int64) -> String {
        let date = Date(timeIntervalSince1970: Double(at) / 1000)
        if Calendar.current.isDateInToday(date) { return pages.deeds_today }
        if Calendar.current.isDateInYesterday(date) { return pages.deeds_yesterday }
        return date.formatted(.dateTime.day().month(.abbreviated).locale(words.locale))
    }

    private func row(_ deed: BotDeed) -> some View {
        let bot = deed.agentId.map { graph.team.agent($0) }
        let when = [clock(deed.at, locale: words.locale), deed.by(pages)].compactMap { $0 }.joined(separator: ", ")
        return HStack(spacing: 12) {
            if let bot {
                BotFace(shape: bot.shape, tone: tone(bot.color), size: 36)
            } else {
                Tile(art: Icons.users, tone: "field")
            }
            VStack(alignment: .leading, spacing: 2) {
                Text(deed.said(pages)).letters(Letters.s15, .semibold).lineLimit(2)
                Note(when)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .accessibilityElement(children: .combine)
            if deed.back == "undone" {
                Note(pages.deeds_undone)
            } else if !deed.comesBack {
                Note(pages.deeds_noWayBack)
            } else if !graph.team.watches {
                PillButton(
                    text: deed.back == "forget" ? pages.deeds_forget : pages.deeds_undo, fill: .quiet, height: 44
                ) { takeBack(deed) }
            }
        }
        .frame(minHeight: 56)
    }

    private func takeBack(_ deed: BotDeed) {
        failed = ""
        Task {
            // What could not be taken back may stand otherwise now.
            failed = words.refused(await graph.turned(.undoDeed(deed.id), asking: Questions.deeds(id)))
        }
    }
}
