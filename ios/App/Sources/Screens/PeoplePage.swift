// Who is let in: inviting one person or several, the role of each and taking somebody out (web/src/people).
import AnarchyShared
import SwiftUI

private let nameMost = 80
private let dayMilliseconds: Int64 = 86_400_000
private let defaultDays = 7

/// Sends a command of these cards; what follows is given the link, of those that make or show one.
private typealias Change = @MainActor (Command, @escaping @MainActor (String) -> Void) -> Void

struct PeopleScreen: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let graph: Graph
    /// Told once: only the hash of it is kept.
    @State var link = ""
    @State var several = false
    @State var failed = ""
    /// An invitation on its way: a second touch would make a second one.
    @State var sending = false
    /// The invitation whose link was copied last.
    @State var copied = ""

    var body: some View {
        let team = graph.team
        let report = team.answer(Questions.people)
        VStack(spacing: 0) {
            Header(title: pages.settingsPage_groups["pessoas"] ?? "")
            Listing(graph: graph, failed: failed) {
                // Who takes care of nobody is told of nobody: only what they divide.
                if !team.who.manages {
                    SharingCard(graph: graph)
                } else if let report {
                    invite
                    withAccess(report)
                    if report.people.count > 1 { SharingCard(graph: graph) }
                    NamedRoles(graph: graph, report: report) { change($0) }
                    RolesCard()
                } else {
                    Note(pages.settingsPage_loading)
                }
            }
        }
        .task(id: team.workspace?.people) { ask() }
    }

    private func ask() {
        if graph.team.who.manages { graph.tell { $0.read(Questions.people) } }
    }

    /// `then` is given the link, of the commands that make or show one.
    private func change(_ command: Command, then: @escaping @MainActor (String) -> Void = { _ in }) {
        guard let session = graph.session else { return }
        failed = ""
        sending = true
        Task {
            let (made, reason): (String?, String?) = await session.told(command, "link")
            sending = false
            if let reason {
                failed = words.refused(reason)
            } else {
                then(made ?? "")
                ask()
            }
        }
    }

    private var invite: some View {
        Card {
            Title(pages.people_invite, size: Letters.s16)
            Segmented(
                name: pages.people_howMany,
                options: [(value: "one", text: pages.people_one), (value: "several", text: pages.people_several)],
                chosen: several ? "several" : "one"
            ) {
                several = $0 == "several"
                link = ""
            }
            if several {
                SeveralInvite(graph: graph, link: $link, change: change)
            } else {
                OneInvite(graph: graph, link: $link, change: change)
            }
            if graph.team.answer(Questions.people)?.public == false && (several || !link.isEmpty) {
                Note(pages.people_onlyHere, ink: Tint.orangeInk)
            }
            Note(pages.people_trust)
        }
        .disabled(sending)
    }

    private func withAccess(_ report: People) -> some View {
        Card(spacing: 0) {
            HStack {
                Title(pages.people_withAccess, size: Letters.s16).frame(maxWidth: .infinity, alignment: .leading)
                Note(pages.people_count(report.people.count))
            }
            .padding(.bottom, 12)
            ForEach(report.people) { person in
                Divider()
                PersonRow(graph: graph, report: report, person: person, change: change)
            }
            ForEach(report.invitations) { invitation in
                Divider()
                invitationRow(invitation)
            }
        }
    }

    private func invitationRow(_ invitation: Invitation) -> some View {
        let name = invitation.label.isEmpty ? pages.people_severalLink : invitation.label
        let days = Int(max(0, (invitation.endsAt - now()) / dayMilliseconds))
        let open = invitation.places > 1
        let entered = open ? "\(pages.people_entered(String(invitation.used), String(invitation.places))) · " : ""
        return PersonLine(name: name, detail: entered + pages.people_ends(days)) {
            IconButton(
                art: copied == invitation.id ? Icons.check : Icons.link,
                label: copied == invitation.id ? words.copied : pages.people_copyLink, size: 44
            ) {
                change(.inviteLink(invitation.id)) { made in
                    guard !made.isEmpty else { return }
                    copy(made, saying: words.copied)
                    copied = invitation.id
                }
            }
            IconButton(
                art: Icons.x, label: open ? pages.people_turnOff : pages.people_cancelInvite(name), size: 44
            ) { change(.removeInvite(invitation.id)) }
        }
    }
}

/// A link lets whoever has it in: it stays on this device, and the reader is told it went.
private func copy(_ link: String, saying done: String) {
    copyHere(link)
    AccessibilityNotification.Announcement(done).post()
}

/// A link that was just made, copied by a button and never written on the screen.
private struct CopyLinkButton: View {
    @Environment(\.words) var words
    let label: String
    let link: String
    @State var copied = false

    var body: some View {
        PillButton(text: copied ? words.copied : label, fill: .strong, wide: true) {
            copy(link, saying: words.copied)
            copied = true
        }
        .accessibilityIdentifier("inviteLink")
    }
}

private func levels(_ words: any Words, of roles: [String] = invitedRoles) -> [(value: String, text: String)] {
    roles.map { (value: $0, text: words.people_roles[$0] ?? $0) }
}

private struct OneInvite: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let graph: Graph
    @Binding var link: String
    let change: Change
    @State var name = ""
    @State var role = "member"
    /// What was typed about whom the link was made for, which may be where to write to them.
    @State var invitedAs = ""

    var body: some View {
        PillField(hint: pages.people_who, text: $name)
            .accessibilityIdentifier("inviteName")
            .onChange(of: name) { if name.count > nameMost { name = String(name.prefix(nameMost)) } }
        Pick(name: pages.people_role, options: levels(words), chosen: role) { role = $0 }
        PillButton(text: pages.people_create, fill: .strong, wide: true) {
            let trimmed = name.trimmingCharacters(in: .whitespacesAndNewlines)
            // What was typed stays until the invitation is made.
            invitedAs = trimmed
            change(.invite(trimmed, role: role)) {
                link = $0
                name = ""
            }
        }
        .disabled(name.allSatisfy(\.isWhitespace))
        .accessibilityIdentifier("inviteCreate")
        Note(pages.people_lasts)
        if !link.isEmpty {
            CopyLinkButton(label: pages.people_copyLink, link: link)
            InviteMail(graph: graph, address: invitedAs, link: link).id(link)
        }
    }
}

/// What goes with a link just made: it is sent from here when there is where to send it from.
private struct InviteMail: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let graph: Graph
    let address: String
    let link: String
    @State var sent = false
    @State var busy = false
    @State var failed = ""

    private var written: Bool { address.wholeMatch(of: /\S+@\S+/) != nil }

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Failure(text: failed)
            if sent {
                Note(pages.people_sentTo(address))
            } else if written, let account = graph.team.answer(Questions.mailAccounts)?.first {
                PillButton(text: pages.people_sendByMail, wide: true) { send(from: account.id) }
                    .disabled(busy)
            } else {
                Note(pages.people_send)
            }
        }
        .task { if written { graph.tell { $0.read(Questions.mailAccounts) } } }
    }

    private func send(from account: String) {
        guard let session = graph.session else { return }
        busy = true
        failed = ""
        let draft: [String: Value] = [
            "account": .text(account), "to": .list([.text(address)]), "subject": .text(pages.people_mailSubject),
            "text": .text(pages.people_mailText(graph.team.myName, link)),
        ]
        Task {
            let (_, refused) = await session.sendNewDraft(draft, chaseDays: nil)
            busy = false
            if let refused { failed = words.refused(refused) } else { sent = true }
        }
    }
}

private struct SeveralInvite: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let graph: Graph
    @Binding var link: String
    let change: Change
    /// The invitations there were before this one, which tell it apart.
    @State var before: Set<String> = []
    @State var places = "5"
    @State var day = Days.adding(defaultDays, to: Days.text(Date()))
    @State var role = "viewer"

    private var count: Int? {
        Int(places).flatMap { placesOfALink.contains($0) ? $0 : nil }
    }

    var body: some View {
        FieldLabel(pages.people_places)
        PillField(hint: pages.people_places, text: $places, keyboard: .numberPad)
        DayField(label: pages.people_until, value: $day)
        Pick(name: pages.people_enterAs, options: levels(words), chosen: role) { role = $0 }
        Note(pages.people_severalHelp)
        if link.isEmpty {
            Submit(text: pages.people_createLink) {
                let ends = Days.moment(day, "23:59")
                before = Set(graph.team.answer(Questions.people)?.invitations.map(\.id) ?? [])
                change(.invite("", role: role, places: count, endsAt: ends)) { link = $0 }
            }
            .disabled(count == nil)
        } else {
            CopyLinkButton(label: pages.people_copy, link: link)
            if let made = graph.team.answer(Questions.people)?.invitations.first(where: { !before.contains($0.id) }) {
                PillButton(text: pages.people_turnOff, fill: .quiet, wide: true) {
                    change(.removeInvite(made.id)) { _ in link = "" }
                }
            }
        }
    }
}

/// A line of who has access: what is done with it goes under the name once the letters are large.
private struct PersonLine<Actions: View>: View {
    @Environment(\.dynamicTypeSize) var letters
    let name: String
    let detail: String
    @ViewBuilder let actions: Actions

    var body: some View {
        Group {
            if letters.isAccessibilitySize {
                VStack(alignment: .trailing, spacing: 8) {
                    said
                    HStack(spacing: 4) { actions }
                }
            } else {
                HStack(spacing: 4) {
                    said
                    actions
                }
            }
        }
        .padding(.vertical, 10)
        .frame(minHeight: 72)
    }

    private var said: some View {
        HStack(spacing: 12) {
            Initial(name: name, size: 40)
            VStack(alignment: .leading, spacing: 2) {
                Text(name).letters(Letters.s15, .medium).lineLimit(2)
                Note(detail)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .accessibilityElement(children: .combine)
    }
}

private struct PersonRow: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let graph: Graph
    let report: People
    let person: Person
    let change: Change
    @State var menu = false
    @State var removing = false
    @State var renaming = false
    @State var typed = ""

    private var you: Bool { person.id == report.you }
    private var name: String { person.name.isEmpty ? (you ? words.you : words.owner) : person.name }

    private var detail: String {
        if let seen = person.seenAt { return words.since(seen) }
        return person.at.map { pages.people_hereAt($0) } ?? pages.people_here
    }

    var body: some View {
        PersonLine(name: name, detail: detail) {
            switch person.role {
            case "owner":
                Tag(words.people_roles["owner"] ?? "")
                if you {
                    IconButton(art: Icons.pencil, label: pages.people_rename, size: 44) {
                        typed = person.name
                        renaming = true
                    }
                }
            // Let in to one group: the role of one is not changed, only taken out.
            case "guest": Tag(words.people_roles["guest"] ?? "")
            default: rolePick
            }
            if person.role != "owner" {
                IconButton(art: Icons.ellipsis, label: pages.people_more(name), size: 44) { menu = true }
            }
        }
        .sheet(isPresented: $menu) {
            ChoiceSheet(
                title: pages.people_more(name),
                choices: [Choice(name: pages.people_remove, danger: true) { removing = true }])
        }
        .sheet(isPresented: $removing) {
            Confirm(
                title: pages.people_removeTitle(name), text: pages.people_removeText, confirm: pages.people_remove
            ) { change(.removePerson(person.id)) { _ in } }
        }
        .sheet(isPresented: $renaming) {
            SheetBox(title: pages.people_rename) {
                PillField(hint: pages.people_rename, text: $typed)
                Submit(text: words.form_save) {
                    renaming = false
                    change(.rename(typed.trimmingCharacters(in: .whitespacesAndNewlines))) { _ in }
                }
                .disabled(typed.allSatisfy(\.isWhitespace))
            }
        }
    }

    private var rolePick: some View {
        let named = report.roles.map { (value: "role:\($0.id)", text: $0.name) }
        let given = levels(words, of: ["admin"] + invitedRoles) + named
        let chosen = person.roleId.map { "role:\($0)" } ?? person.role
        return Pick(name: pages.people_roleOf(name), options: given, chosen: chosen) { picked in
            let named = report.roles.first { "role:\($0.id)" == picked }
            change(.setRole(person.id, role: named?.role ?? picked, roleId: named?.id)) { _ in }
        }
        .frame(maxWidth: 150)
    }
}
