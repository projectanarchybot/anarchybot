// What the store opens to put something in the team: a bot, which arrives as one of a file does, shown whole
// before it is accepted, and a skill, with the bots that learn it. Nothing is made without the touch.
import AnarchyShared
import SwiftUI

/// The file of one bot of the store, as one exported from another server is written.
private func filesOf(_ bot: ReadyBot, _ pages: any PageWords) -> [BotSource] {
    let one: [String: Value] = [
        "name": .text(pages.laterBots_bots_name[bot.key] ?? ""),
        "role": .text(pages.ready_cards_title[bot.key] ?? ""),
        "instructions": .text(pages.laterBots_bots_instructions[bot.key] ?? ""),
        "shape": .text(bot.shelf?.shape ?? ""), "color": .text(bot.shelf?.color ?? ""),
    ]
    let file = Value.object(["anarchyBots": .number(1), "bots": .list([.object(one)])])
    let data = (try? JSONEncoder().encode(file)) ?? Data()
    return [BotSource(path: "bot.json", text: String(decoding: data, as: UTF8.self))]
}

struct StoreBot: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    @Environment(\.dismiss) var dismiss
    let graph: Graph
    let way: Way
    let bot: ReadyBot
    @State private var read: ShownBot?
    @State private var whole = false
    @State private var failure = ""
    @State private var accepting = false

    var body: some View {
        SheetBox(title: pages.sharing_receiveTitle) {
            if let read {
                shown(read)
            } else if failure.isEmpty {
                Text(pages.settingsPage_loading).letters().foregroundStyle(Tint.muted)
            }
            Failure(text: failure)
            if read != nil {
                Submit(text: pages.sharing_accept, action: accept)
                    .disabled(accepting)
                    .accessibilityIdentifier("acceptBots")
            }
            PillButton(text: words.cancel, fill: .quiet, wide: true) { dismiss() }
        }
        .task {
            guard let session = graph.session else { return }
            let (told, reason) = await session.told(.readBots(filesOf(bot, pages)), "botsRead") as (BotsRead?, String?)
            read = told?.problem == nil ? told?.bots.first : nil
            if read == nil { failure = reason.map { words.refused($0) } ?? pages.sharing_problems_invalid }
        }
    }

    @ViewBuilder
    private func shown(_ read: ShownBot) -> some View {
        HStack(spacing: 14) {
            BotFace(shape: read.shape, tone: tone(read.color), size: 56, state: .resting)
            VStack(alignment: .leading, spacing: 0) {
                Title(read.name, size: Letters.s18)
                Note(read.role)
            }
        }
        HStack(spacing: 12) {
            Tile(art: Icons.sparkle, tone: "violet")
            VStack(alignment: .leading, spacing: 0) {
                Text(pages.sharing_way).letters(Letters.s15, .semibold)
                Note(pages.sharing_readWhole)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            PillButton(text: pages.sharing_read, height: 44) { whole.toggle() }
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 8)
        .frame(minHeight: 60)
        .background(Tint.field, in: RoundedRectangle(cornerRadius: 18))
        if whole { Text(read.way).letters().padding(.horizontal, 14) }
        Aside(art: Icons.lock, text: pages.sharing_noPermission(read.name))
    }

    private func accept() {
        guard let session = graph.session, !accepting else { return }
        accepting = true
        failure = ""
        let agentId = newId()
        let command = Command.acceptBots(filesOf(bot, pages), chosen: [0], agentId: agentId)
        Task {
            let reason = await session.refusal(command)
            accepting = false
            if let reason {
                failure = words.refused(reason)
            } else {
                dismiss()
                way.go(.form("agentes", agentId))
            }
        }
    }
}

struct LearnSkill: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    @Environment(\.dismiss) var dismiss
    let graph: Graph
    let skill: ShopSkill
    @State private var chosen: Set<String> = []
    @State private var failure = ""
    @State private var saving = false
    @State private var id = newId()

    var body: some View {
        SheetBox(title: skill.name) {
            Text(skill.about).letters().foregroundStyle(Tint.muted)
            ForEach(graph.team.bots) { bot in
                HStack(spacing: 12) {
                    BotFace(shape: bot.shape, tone: tone(bot.color), size: 32)
                    Text(bot.name).letters().frame(maxWidth: .infinity, alignment: .leading)
                    CheckMark(done: chosen.contains(bot.id), label: bot.name) { on in
                        if on { chosen.insert(bot.id) } else { chosen.remove(bot.id) }
                    }
                }
            }
            Aside(art: Icons.shield, text: pages.ready_nothingNew)
            Failure(text: failure)
            Submit(text: pages.ready_put, action: put)
                .disabled(chosen.isEmpty || saving)
                .accessibilityIdentifier("skillPut")
            PillButton(text: words.cancel, fill: .quiet, wide: true) { dismiss() }
        }
    }

    private func put() {
        guard let session = graph.session, let look = skillLooks[skill.key] else { return }
        saving = true
        failure = ""
        let command = Command.putSkill(
            id, name: skill.name, about: skill.about, text: skill.text, icon: look.mark, color: look.tone,
            agentIds: chosen.sorted())
        Task {
            let reason = await session.refusal(command)
            saving = false
            if let reason {
                failure = words.refused(reason)
            } else {
                graph.tell { $0.read(Questions.skills) }
                dismiss()
            }
        }
    }
}
