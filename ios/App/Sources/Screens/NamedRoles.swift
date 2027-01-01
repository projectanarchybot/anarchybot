// The roles with a name (web/src/people/NamedRoles.svelte). The administrator's comes with the program.
import AnarchyShared
import SwiftUI

/// As the server holds the name of a role.
private let nameMost = 40
private let builtIn = "admin"

/// Which role is open: its id, `admin` for the one of the program, empty for a new one.
struct OpenedRole: Identifiable {
    let id: String
}

struct NamedRoles: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let graph: Graph
    let report: People
    let change: (Command) -> Void
    @State var open: OpenedRole?

    var body: some View {
        TitledCard(art: Icons.contact, tone: "blue", title: pages.namedRoles_title) {
            IconButton(art: Icons.plus, label: pages.namedRoles_add, size: 44, fill: Tint.field) {
                open = OpenedRole(id: "")
            }
        } content: {
            row(Icons.shield, "blue", words.people_roles[builtIn] ?? "", pages.namedRoles_cares, id: builtIn)
            ForEach(report.roles) { role in
                row(Icons.smile, "pink", role.name, said(role), id: role.id)
            }
        }
        .sheet(item: $open) { RoleSheet(graph: graph, report: report, id: $0.id, change: change) }
    }

    private func said(_ role: NamedRole) -> String {
        switch role.role {
        case "admin": pages.namedRoles_cares
        case "viewer": pages.namedRoles_watches
        default: pages.namedRoles_talks(role.bots?.count ?? -1, role.answers)
        }
    }

    private func row(_ art: Art, _ tint: String, _ name: String, _ detail: String, id: String) -> some View {
        Button {
            open = OpenedRole(id: id)
        } label: {
            HStack(spacing: 12) {
                Tile(art: art, tone: tint)
                VStack(alignment: .leading, spacing: 2) {
                    Text(name).letters(Letters.s15, .semibold).lineLimit(1)
                    Note(detail)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                Icon(art: Icons.chevronRight, ink: Tint.muted, size: 18)
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 10)
            .frame(minHeight: 60)
            .background(Tint.field, in: RoundedRectangle(cornerRadius: 16))
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }
}

private struct RoleSheet: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    @Environment(\.dismiss) var dismiss
    let graph: Graph
    let report: People
    let id: String
    let change: (Command) -> Void
    @State var name: String
    @State var level: String
    @State var answers: Bool
    @State var every: Bool
    @State var bots: [String]

    init(graph: Graph, report: People, id: String, change: @escaping (Command) -> Void) {
        self.graph = graph
        self.report = report
        self.id = id
        self.change = change
        let role = report.roles.first { $0.id == id }
        _name = State(initialValue: role?.name ?? "")
        _level = State(initialValue: role?.role ?? "member")
        _answers = State(initialValue: role?.answers ?? true)
        _every = State(initialValue: role?.bots == nil)
        _bots = State(initialValue: role?.bots ?? [])
    }

    private var role: NamedRole? { report.roles.first { $0.id == id } }

    private var holders: [Person] {
        report.people.filter { person in
            if id == builtIn { return person.role == builtIn && person.roleId == nil }
            return role != nil && person.roleId == id
        }
    }

    private var title: String {
        if id == builtIn { return words.people_roles[builtIn] ?? "" }
        return role?.name ?? pages.namedRoles_newTitle
    }

    var body: some View {
        SheetBox(title: title) {
            if id == builtIn {
                Text(pages.namedRoles_cares).letters()
                who
            } else {
                fields
                actions
            }
        }
    }

    @ViewBuilder
    private var who: some View {
        Named(pages.namedRoles_who)
        let names = holders.map(\.name).joined(separator: ", ")
        Note(names.isEmpty ? pages.namedRoles_nobody : names)
    }

    @ViewBuilder
    private var fields: some View {
        Named(pages.namedRoles_name)
        PillField(hint: pages.namedRoles_name, text: $name)
            .accessibilityIdentifier("roleName")
            .onChange(of: name) { if name.count > nameMost { name = String(name.prefix(nameMost)) } }
        Named(pages.namedRoles_level)
        Segmented(
            name: pages.namedRoles_level,
            options: ["viewer", "member", "admin"].map { (value: $0, text: words.people_roles[$0] ?? $0) },
            chosen: level
        ) { level = $0 }
        if level != "viewer" { SwitchLine(label: pages.namedRoles_answers, on: $answers) }
        if level == "member" {
            SwitchLine(label: pages.namedRoles_allBots, on: $every)
            if !every {
                Note(pages.namedRoles_bots)
                ForEach(graph.team.bots) { bot in
                    HStack(spacing: 12) {
                        BotFace(shape: bot.shape, tone: tone(bot.color), size: 32)
                        SwitchLine(
                            label: bot.name,
                            on: Binding(
                                get: { bots.contains(bot.id) },
                                set: { on in bots = on ? bots + [bot.id] : bots.filter { $0 != bot.id } }))
                    }
                }
            }
        }
        if role != nil {
            who
            if !holders.isEmpty { Note(pages.namedRoles_held) }
        }
    }

    private var actions: some View {
        VStack(spacing: 8) {
            Submit(text: words.form_save) {
                let named = NamedRole(
                    id: role?.id ?? newId(), name: name.trimmingCharacters(in: .whitespacesAndNewlines), role: level,
                    answers: level != "viewer" && answers, bots: level == "member" && !every ? bots : nil)
                change(.putRole(named))
                dismiss()
            }
            .disabled(name.allSatisfy(\.isWhitespace))
            if let role, holders.isEmpty {
                PillButton(text: pages.namedRoles_remove, fill: .quiet, wide: true) {
                    change(.removeRole(role.id))
                    dismiss()
                }
            }
        }
    }
}
