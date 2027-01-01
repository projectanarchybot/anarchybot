// The e-mail of the person on a phone (web/src/mail and web/src/linking/LinkMail.svelte): what waits for a yes,
// what was not answered, what arrived, and the way to link an account.
import AnarchyShared
import SwiftUI

/// What the pages of e-mail read.
struct Mailbox {
    let linked: Bool
    let accounts: [MailAccount]
    let inbox: MailList?
    let drafts: [MailDraft]
    let awaited: [MailAwaited]

    init(_ team: TeamState) {
        linked = team.workspace?.mailOf.contains(team.me) == true
        accounts = team.answer(Questions.mailAccounts) ?? []
        inbox = team.answer(Questions.inbox)
        let removed = team.writes.filter { $0.command.type == "removeMailDraft" }
            .compactMap { $0.command.fields["id"]?.string }
        drafts = (team.answer(Questions.mailDrafts) ?? []).filter { !removed.contains($0.id) }
        awaited = team.answer(Questions.mailAwaited) ?? []
    }
}

extension View {
    /// Asks for the e-mail of who has an account linked, again when the server says it changed.
    func readsMail(_ graph: Graph) -> some View {
        let team = graph.team
        let linked = Mailbox(team).linked
        return task(id: "\(linked) \(team.workspace?.mailRev ?? 0)") {
            guard linked else { return }
            graph.tell {
                $0.read(Questions.mailAccounts)
                $0.read(Questions.inbox)
                $0.read(Questions.mailDrafts)
                $0.read(Questions.mailAwaited)
            }
        }
    }
}

/// The lists that may be left, asked about before it is done.
private struct Leaving: Identifiable {
    let heads: [MailHead]

    var id: String { heads.map(\.id).joined(separator: " ") }
}

struct MailScreen: View {
    @Environment(\.locale) var locale
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    @Environment(\.dismiss) var dismiss
    let graph: Graph
    let way: Way
    @State var account = ""
    @State var search: String?
    @State var newsletters = false
    @State var composing = false
    @State var linking = false
    @State private var offering = false
    @State var sorted = false
    @State var leaving: Leaving?

    var body: some View {
        let team = graph.team
        let mail = Mailbox(team)
        Group {
            if offering {
                LinkedOffers(graph: graph, mail: true) { offering = false }
            } else if !mail.linked || linking {
                MailLink(
                    graph: graph, accounts: mail.accounts, back: { if linking { linking = false } else { dismiss() } },
                    askForHelp: { way.ask(team, pages.linking_mailHelp) },
                    done: {
                        linking = false
                        offering = team.offers
                    })
            } else {
                list(mail)
            }
        }
        .readsMail(graph)
    }

    private func list(_ mail: Mailbox) -> some View {
        let team = graph.team
        let groups = groupMail(
            mail.inbox?.messages ?? [], mail.drafts, mail.awaited, account: account.isEmpty ? nil : account,
            search: search ?? "")
        return VStack(spacing: 0) {
            Header(title: words.apps["email"] ?? "") {
                IconButton(art: Icons.search, label: pages.mailPage_search, size: 44) {
                    search = search == nil ? "" : nil
                }
                if !team.watches && !mail.accounts.isEmpty {
                    AddButton(label: pages.mailPage_write) { composing = true }
                        .accessibilityIdentifier("writeMail")
                }
            }
            Listing(graph: graph, spacing: 2) {
                if mail.accounts.count > 1 {
                    Segmented(
                        name: pages.mailPage_accounts,
                        options: [("", pages.mailPage_all)] + mail.accounts.map { ($0.id, $0.name) }, chosen: account
                    ) { account = $0 }
                }
                if search != nil {
                    PillField(
                        hint: pages.mailPage_searchLabel,
                        text: Binding(get: { search ?? "" }, set: { search = $0 }), leading: Icons.search)
                }
                if let failed = mail.inbox?.failed, !failed.isEmpty {
                    Failure(text: pages.mailPage_failed(failed.joined(separator: ", ")))
                }
                if sorted { undo }
                if mail.inbox != nil && groups.isEmpty {
                    Text((search ?? "").isEmpty ? pages.mailPage_nothing : pages.mailPage_nothingFound)
                        .letters().foregroundStyle(Tint.muted).padding(.vertical, 12)
                }
                rows(groups)
                PillButton(text: pages.mailPage_linkAnother, fill: .quiet, height: 44) { linking = true }
            }
        }
        .privacySensitive()
        .sheet(isPresented: $composing) {
            Compose(graph: graph, accounts: mail.accounts, account: account.isEmpty ? nil : account)
        }
        .sheet(item: $leaving) { asked in
            let one = asked.heads.count == 1 && !asked.heads[0].newsletter ? asked.heads.first : nil
            Confirm(
                title: one.map { pages.mailPage_leaveOneTitle($0.from.name) }
                    ?? pages.mailPage_leaveTitle(asked.heads.count),
                text: pages.mailPage_leaveText, confirm: pages.mailPage_leaveConfirm
            ) {
                let heads = asked.heads
                graph.tell { session in for head in heads { session.write(.unsubscribeMail(head.id)) } }
            }
        }
    }

    private var undo: some View {
        HStack(spacing: 12) {
            Text(pages.mailPage_archived).letters().frame(maxWidth: .infinity, alignment: .leading)
            PillButton(text: pages.mailPage_undo, fill: .quiet, height: 44) {
                graph.tell { $0.write(.undoMailSort()) }
                sorted = false
            }
        }
    }

    @ViewBuilder
    private func heading(_ text: String, unless empty: Bool) -> some View {
        if !empty { Heading(text).padding(.top, 8) }
    }

    @ViewBuilder
    private func rows(_ groups: MailGroups) -> some View {
        let team = graph.team
        heading(pages.mailPage_groups_ready, unless: groups.ready.isEmpty)
        ForEach(groups.ready) { ready in
            let head = ready.answered
            let name = head.map(sender) ?? nameOf(ready.draft.to.first ?? "")
            MailRow(
                name: name, subject: head?.subject ?? ready.draft.subject,
                time: words.when(head?.at ?? ready.draft.changedAt, locale: locale),
                open: { way.go(.form("email", ready.draft.id)) }
            ) {
                if let id = ready.draft.agentId {
                    let bot = team.agent(id)
                    BotFace(shape: bot.shape, tone: tone(bot.color), size: 32)
                }
            }
        }
        heading(pages.mailPage_groups_waiting, unless: groups.waiting.isEmpty)
        ForEach(groups.waiting, id: \.messageId) { sent in
            let since = Days.text(Date(timeIntervalSince1970: Double(sent.sentAt) / 1000))
            MailRow(
                name: sent.name ?? sent.recipient,
                subject: pages.mailPage_since(sent.subject, daysBetween(since, Days.text(Date()))),
                time: words.when(sent.sentAt, locale: locale)
            ) {
                if !team.watches {
                    PillButton(text: pages.mailPage_chase, height: 44) {
                        open(["follows": .text(sent.messageId), "text": .text(pages.mailPage_chaseText)])
                    }
                }
            }
        }
        let arrived = newsletters ? groups.arrived + groups.newsletters : groups.arrived
        heading(pages.mailPage_groups_arrived, unless: arrived.isEmpty)
        ForEach(arrived) { head in
            MailRow(
                name: sender(head), subject: head.subject, time: words.when(head.at, locale: locale),
                open: { way.go(.form("email", head.id)) })
        }
        if !groups.newsletters.isEmpty && !newsletters {
            Card {
                Button {
                    newsletters = true
                } label: {
                    Text(pages.mailPage_newsletters(groups.newsletters.count))
                        .letters().frame(maxWidth: .infinity, minHeight: 44, alignment: .leading)
                        .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                if !team.watches {
                    PillButton(text: pages.mailPage_leaveThem, height: 44) {
                        leaving = Leaving(heads: groups.newsletters)
                    }
                }
            }
        }
    }

    /// Makes a draft and opens it.
    private func open(_ draft: [String: Value]) {
        guard let session = graph.session else { return }
        Task {
            if let made = await session.keepDraft(draft).0 { way.go(.form("email", made.id)) }
        }
    }
}

/// Who a message is from, by name when it says one.
func sender(_ head: MailHead) -> String {
    head.from.name.isEmpty ? head.from.address : head.from.name
}

private struct MailRow<End: View>: View {
    let name: String
    let subject: String
    let time: String
    var open: (() -> Void)?
    @ViewBuilder var end: End

    var body: some View {
        HStack(spacing: 14) {
            if let open {
                Button(action: open) { told }.buttonStyle(.plain)
            } else {
                told
            }
            end
        }
        .frame(minHeight: 68)
    }

    private var told: some View {
        HStack(spacing: 14) {
            Text(String(name.prefix(1)).uppercased())
                .letters(Letters.s15, .semibold)
                .frame(width: 44, height: 44)
                .background(Tint.field, in: Circle())
                .accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 2) {
                HStack(spacing: 8) {
                    Text(name).letters(Letters.s15, .semibold).lineLimit(1)
                        .frame(maxWidth: .infinity, alignment: .leading)
                    Note(time)
                }
                Text(subject).letters().foregroundStyle(Tint.muted).lineLimit(1)
            }
        }
        .contentShape(Rectangle())
        .accessibilityElement(children: .combine)
    }
}

extension MailRow where End == EmptyView {
    init(name: String, subject: String, time: String, open: (() -> Void)? = nil) {
        self.init(name: name, subject: subject, time: time, open: open) { EmptyView() }
    }
}

/// The way to link an account, and those linked.
private struct MailLink: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let graph: Graph
    let accounts: [MailAccount]
    let back: () -> Void
    let askForHelp: () -> Void
    let done: () -> Void
    // A password is typed here: none of this is kept on the device.
    @State var address = ""
    @State var password = ""
    @State var busy = false
    @State var failed: String?
    @State var unlinking: MailAccount?

    var body: some View {
        VStack(spacing: 0) {
            Header(title: words.apps["email"] ?? "", back: back)
            Listing(graph: graph, spacing: 12) {
                Title(pages.linking_mailTitle, size: Letters.s20)
                Text(pages.linking_mailNote).letters().foregroundStyle(Tint.muted)
                ForEach(accounts) { card($0) }
                if !graph.team.watches { form }
            }
        }
        .privacySensitive()
        .sheet(item: $unlinking) { one in
            Confirm(
                title: pages.linking_removeTitle(one.name), text: pages.linking_removeText,
                confirm: pages.linking_remove(one.name)
            ) { put(.removeMailAccount(one.id)) }
        }
    }

    private func card(_ one: MailAccount) -> some View {
        Card {
            Text(one.name).letters(Letters.s15, .semibold).lineLimit(1)
            Note(one.address).lineLimit(1)
            PillButton(text: pages.linking_unlink, height: 44) { unlinking = one }
            if let error = one.error {
                Note(words.linking_errors[error] ?? error, ink: Tint.orangeInk)
                PillButton(text: pages.linking_retry, fill: .quiet, height: 44) { put(.refreshMail()) }
            }
        }
    }

    @ViewBuilder
    private var form: some View {
        if let failed {
            Failure(text: failed == "missing" ? pages.linking_mailNotFound : pages.linking_failed)
            if failed == "missing" { PillButton(text: pages.linking_askBot, height: 44, action: askForHelp) }
        }
        FieldLabel(pages.linking_mail)
        PillField(hint: pages.linking_mail, text: $address, keyboard: .emailAddress)
            .accessibilityIdentifier("mailAddress")
        FieldLabel(pages.linking_password)
        PillField(hint: pages.linking_password, text: $password, secret: true)
            .accessibilityIdentifier("mailPassword")
        FieldLabel(pages.linking_passwordHelp)
        Submit(text: busy ? pages.linking_linking : pages.linking_link) {
            let account = address.trimmingCharacters(in: .whitespacesAndNewlines)
            put(.addMailAccount(account, password: password), then: done)
        }
        .disabled(address.allSatisfy(\.isWhitespace) || password.isEmpty || busy)
    }

    private func put(_ command: Command, then: @escaping () -> Void = {}) {
        guard let session = graph.session else { return }
        busy = true
        failed = nil
        Task {
            failed = await session.refusal(command)
            busy = false
            if failed == nil { then() }
        }
    }
}
