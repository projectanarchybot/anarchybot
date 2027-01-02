// What the page of people says of everybody (web/src/people/SharingCard.svelte and RolesCard.svelte): what the
// person divides with who lives with them, and what each role may do.
import AnarchyShared
import SwiftUI

private struct Divided {
    let share: String
    let art: Art
    let tone: String
    let name: String
    let on: String
    let alone: String
}

struct SharingCard: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let graph: Graph
    /// What was just turned and the server has not said yet.
    @State var sent: [String]?
    @State var failed = ""

    var body: some View {
        let divided = sent ?? graph.team.answer(Questions.shares)
        // What of a calendar is of the house is only what is marked so, on or off.
        let rows = [
            Divided(
                share: "shopping", art: Icons.shoppingBasket, tone: "violet", name: pages.divides_shopping_name,
                on: pages.divides_shopping_on, alone: pages.divides_alone),
            Divided(
                share: "calendar", art: Icons.calendar, tone: "red", name: pages.divides_calendar_name,
                on: pages.divides_calendar_on, alone: pages.divides_calendar_on),
            Divided(
                share: "bills", art: Icons.receipt, tone: "green", name: pages.divides_bills_name,
                on: pages.divides_bills_on, alone: pages.divides_alone),
            Divided(
                share: "spending", art: Icons.wallet, tone: "orange", name: pages.divides_spending_name,
                on: pages.divides_spending_on, alone: pages.divides_alone),
        ]
        Card {
            HStack(spacing: 12) {
                Tile(art: Icons.users, tone: "violet")
                Title(pages.divides_title, size: Letters.s16)
            }
            Failure(text: failed)
            ForEach(rows, id: \.share) { row in
                let on = divided?.contains(row.share) == true
                HStack(spacing: 12) {
                    Tile(art: row.art, tone: row.tone)
                    SwitchLine(
                        label: row.name,
                        on: Binding(get: { on }, set: { turn(row.share, $0, divided ?? []) }),
                        help: on ? row.on : row.alone)
                }
                .disabled(divided == nil)
            }
            Note(pages.divides_never)
        }
        .task(id: graph.team.link == .online) { graph.tell { $0.read(Questions.shares) } }
        .onChange(of: graph.team.answer(Questions.shares)) { sent = nil }
    }

    private func turn(_ share: String, _ on: Bool, _ divided: [String]) {
        guard let session = graph.session else { return }
        sent = on ? divided + [share] : divided.filter { $0 != share }
        failed = ""
        Task {
            if let reason = await session.refusal(.setShare(share, on: on)) {
                failed = words.refused(reason)
                sent = nil
            }
            graph.tell { $0.read(Questions.shares) }
        }
    }
}

/// The roles, from the least: each may do what the ones before it may.
private let roles = ["viewer", "member", "admin", "owner"]
private let cell = 54.0

/// What each role may do, as the server holds it.
struct RolesCard: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages

    var body: some View {
        let names = roles.map { $0 == "admin" ? pages.people_adminShort : words.people_roles[$0] ?? "" }
        // The least role with each ability.
        let abilities: [(text: String, least: Int)] = [
            (pages.people_abilities_read, 0), (pages.people_abilities_talk, 1), (pages.people_abilities_answer, 1),
            (pages.people_abilities_agents, 1), (pages.people_abilities_invite, 2),
            (pages.people_abilities_accounts, 3),
        ]
        Card(spacing: 4) {
            Title(pages.people_can, size: Letters.s16)
            HStack(spacing: 0) {
                Color.clear.frame(maxWidth: .infinity, maxHeight: 1)
                ForEach(names, id: \.self) { name in
                    Text(name)
                        .letters(Letters.s12, .medium)
                        .foregroundStyle(Tint.muted)
                        .lineLimit(1)
                        .minimumScaleFactor(0.5)
                        .frame(width: cell)
                }
            }
            .accessibilityElement(children: .combine)
            ForEach(abilities, id: \.text) { ability in
                HStack(spacing: 0) {
                    Text(ability.text).letters(Letters.s13).frame(maxWidth: .infinity, alignment: .leading)
                    ForEach(names.indices, id: \.self) { at in
                        Group {
                            if at >= ability.least {
                                Icon(art: Icons.check, ink: Tint.greenInk, size: 16)
                            } else {
                                Text("—").letters(Letters.s13).foregroundStyle(Tint.muted)
                            }
                        }
                        .frame(width: cell)
                    }
                }
                .frame(minHeight: 48)
                .accessibilityElement(children: .ignore)
                .accessibilityAddTraits(.isStaticText)
                .accessibilityLabel(
                    "\(ability.text). "
                        + names.indices.map {
                            "\(names[$0]): \($0 >= ability.least ? pages.people_yes : pages.people_no)"
                        }
                        .joined(separator: ", "))
            }
        }
        // Four columns beside the text have no room for letters larger than this.
        .dynamicTypeSize(...DynamicTypeSize.accessibility1)
        .accessibilityIdentifier("rolesCard")
    }
}
