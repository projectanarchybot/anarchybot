// Who of the house uses a bot, and who of them may change it (web/src/agents/BotUseCard.svelte).
import AnarchyShared
import SwiftUI

struct BotUseCard: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let graph: Graph
    let id: String
    let name: String
    /// What was just turned and the server has not said yet.
    @State var sent: BotPeople?
    @State var failed = ""

    private var told: BotPeople? { graph.team.answer(Questions.botPeople(id)) }

    var body: some View {
        VStack(spacing: 0) {
            // Only who may say it is shown the card.
            if let use = sent ?? told, told?.sets == true { card(use) }
        }
        .task(id: graph.team.link == .online) { graph.tell { $0.read(Questions.botPeople(id)) } }
        .onChange(of: told) { sent = nil }
    }

    private func card(_ use: BotPeople) -> some View {
        let audiences = [
            ("mine", pages.botUse_audience_mine), ("everybody", pages.botUse_audience_everybody),
            ("chosen", pages.botUse_audience_chosen),
        ]
        // Whoever a bot is of uses it anyway, and so does who says it of one that is nobody's.
        let owner = use.owner ?? graph.team.me
        return TitledCard(art: Icons.users, tone: "violet", title: pages.botUse_title(name)) {
            Failure(text: failed)
            ForEach(audiences, id: \.0) { audience, label in
                OptionRow(text: label, on: use.audience == audience) {
                    var next = use
                    next.audience = audience
                    save(next)
                }
                .padding(.horizontal, 14)
                .background(Tint.field, in: RoundedRectangle(cornerRadius: 16))
            }
            if use.audience == "chosen" {
                ForEach((graph.team.workspace?.people ?? []).filter { $0.id != owner }) { person in
                    PersonUse(person: person, chosen: use.people.first { $0.id == person.id }) {
                        save(use.giving(person.id, $0))
                    }
                }
            }
        }
    }

    private func save(_ next: BotPeople) {
        sent = next
        failed = ""
        Task {
            if let reason = await graph.turned(.setBotPeople(id, next), asking: Questions.botPeople(id)) {
                failed = words.refused(reason)
                sent = nil
            }
        }
    }
}

/// One person of the house: `give` is told whether they change the bot, or nothing for not using it.
private struct PersonUse: View {
    @Environment(\.pages) var pages
    let person: Person
    let chosen: BotUser?
    let give: (Bool?) -> Void
    @State var open = false

    private var said: String {
        guard let chosen else { return pages.botUse_none }
        return chosen.changes ? pages.botUse_change : pages.botUse_use
    }

    var body: some View {
        Button {
            open = true
        } label: {
            HStack(spacing: 12) {
                Initial(name: person.name, size: 40)
                VStack(alignment: .leading, spacing: 2) {
                    Text(person.name).letters(Letters.s15, .medium).lineLimit(1)
                    Note(said)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                Icon(art: Icons.chevronDown, ink: Tint.muted, size: 18)
            }
            .frame(minHeight: 52)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel("\(pages.botUse_of(person.name)): \(said)")
        .accessibilityIdentifier("using-\(person.id)")
        .sheet(isPresented: $open) {
            ChoiceSheet(
                title: pages.botUse_of(person.name),
                choices: [
                    Choice(name: pages.botUse_change) { give(true) },
                    Choice(name: pages.botUse_use) { give(false) },
                    Choice(name: pages.botUse_none) { give(nil) },
                ])
        }
    }
}
