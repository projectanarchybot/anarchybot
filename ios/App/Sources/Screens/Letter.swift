// One message and the reply to it, and the sheet that writes a new one (web/src/mail: Letter, Reply and
// Compose).
import AnarchyShared
import SwiftUI

private let textMost = 100_000

/// `id` is that of a message that arrived, or of a draft.
struct LetterScreen: View {
    @Environment(\.locale) var locale
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    @Environment(\.dismiss) var dismiss
    let graph: Graph
    let way: Way
    let id: String
    @State var options = false
    @State var moving = false
    @State var leaving = false

    var body: some View {
        let team = graph.team
        let mail = Mailbox(team)
        let draft = mail.drafts.first { $0.id == id || $0.answers == id }
        let messageId = draft != nil ? draft?.answers : mail.inbox?.messages.first { $0.id == id }?.id
        let head = mail.inbox?.messages.first { $0.id == messageId }
        let message = messageId.flatMap { team.answer(Questions.mailMessage($0)) }
        VStack(spacing: 0) {
            Header(title: head?.subject ?? draft?.subject ?? "") {
                if head != nil && !team.watches {
                    IconButton(art: Icons.ellipsis, label: pages.mailPage_more, size: 44) { options = true }
                }
            }
            Listing(graph: graph, spacing: 12) {
                if let message { read(message) }
                if let draft {
                    ReplyCard(graph: graph, draft: draft) { dismiss() }.id(draft.id)
                } else if let head, !team.watches {
                    PillButton(text: pages.mailPage_reply, wide: true) {
                        graph.tell { session in
                            Task { _ = await session.keepDraft(["replyTo": .text(head.id)]) }
                        }
                    }
                    .accessibilityIdentifier("replyMail")
                }
            }
        }
        .privacySensitive()
        .readsMail(graph)
        .task(id: "\(messageId ?? "") \(team.workspace?.mailRev ?? 0)") {
            if let messageId { graph.tell { $0.read(Questions.mailMessage(messageId)) } }
        }
        .sheet(isPresented: $options) {
            if let head { ChoiceSheet(title: head.subject, choices: choices(head)) }
        }
        .sheet(isPresented: $moving) {
            NameSheet(title: pages.mailPage_folder) { if let messageId { sort(messageId, $0) } }
        }
        .sheet(isPresented: $leaving) {
            if let head {
                Confirm(
                    title: pages.mailPage_leaveOneTitle(head.from.name), text: pages.mailPage_leaveText,
                    confirm: pages.mailPage_leaveConfirm
                ) { graph.tell { $0.write(.unsubscribeMail(head.id)) } }
            }
        }
    }

    private func choices(_ head: MailHead) -> [Choice] {
        var choices = [
            Choice(name: pages.mailPage_archive) { sort(head.id, "archive") },
            Choice(name: pages.mailPage_move) { moving = true },
        ]
        if head.unsubscribe { choices.append(Choice(name: pages.mailPage_leaveOne) { leaving = true }) }
        return choices
    }

    private func sort(_ messageId: String, _ to: String) {
        graph.tell { $0.write(.sortMail(messageId, to: to)) }
        dismiss()
    }

    @ViewBuilder
    private func read(_ message: MailMessage) -> some View {
        let from = message.from.name.isEmpty ? message.from.address : message.from.name
        Note("\(from), \(words.when(message.at, locale: locale))")
        // As it came: nothing in it is a link, and nothing it names is fetched.
        Text(verbatim: message.text).letters(Letters.s16).textSelection(.enabled)
        if message.cut { Note(pages.mailPage_cut) }
        ForEach(Array(message.files.enumerated()), id: \.offset) { _, file in
            Note("\(file.name), \(words.fileSize(file.bytes))")
        }
    }
}

/// The reply ready: it is read, changed, and goes only when the person sends it.
private struct ReplyCard: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let graph: Graph
    let draft: MailDraft
    let sent: () -> Void
    @State var edited: String?
    /// When what is being typed over was changed.
    @State var over: Int64?
    /// When the draft a bot was asked to write again had been changed.
    @State var asked: Int64?
    @State var dropping = false
    @State var gone = false
    @State var busy = false
    @State var failed = ""

    private var text: String { edited ?? draft.text }
    private var conflict: Bool { edited != nil && over != draft.changedAt && edited != draft.text }
    private var isReply: Bool { draft.answers != nil }

    var body: some View {
        let team = graph.team
        let bot = draft.agentId.map { team.agent($0) }
        Card {
            HStack(spacing: 12) {
                if let bot { BotFace(shape: bot.shape, tone: tone(bot.color), size: 36) }
                VStack(alignment: .leading, spacing: 2) {
                    Text(bot.map { pages.mailPage_wrote($0.name) } ?? pages.mailPage_yours)
                        .letters(Letters.s15, .semibold)
                    Note(pages.mailPage_to(draft.to.map(addressOf).joined(separator: ", "))).lineLimit(2)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            if !isReply { Note(draft.subject) }
            if conflict {
                Meanwhile(
                    note: pages.mailPage_changedNote, label: pages.mailPage_text, theirs: draft.text, mine: text,
                    keep: { over = draft.changedAt }, take: { edited = nil })
            }
            if team.watches {
                Text(verbatim: text).letters()
            } else {
                PillField(hint: pages.mailPage_text, text: typed, lines: 12)
                    .accessibilityIdentifier("replyText")
            }
            if asked == draft.changedAt, let bot { Note(pages.mailPage_writing(bot.name)) }
            Failure(text: failed)
            if !team.watches { buttons(bot) }
        }
        // What was typed is kept when the person leaves.
        .onDisappear {
            guard !gone, !conflict, let edited, edited != draft.text else { return }
            let kept: [String: Value] = ["id": .text(draft.id), "text": .text(edited)]
            graph.tell { session in Task { _ = await session.keepDraft(kept) } }
        }
        .sheet(isPresented: $dropping) {
            Confirm(
                title: pages.mailPage_dropTitle, text: pages.mailPage_dropText, confirm: pages.mailPage_dropConfirm
            ) {
                gone = true
                let id = draft.id
                graph.tell { $0.write(.removeMailDraft(id)) }
                sent()
            }
        }
    }

    private var typed: Binding<String> {
        Binding(
            get: { text },
            set: {
                guard $0 != text else { return }
                if edited == nil { over = draft.changedAt }
                edited = String($0.prefix(textMost))
            })
    }

    @ViewBuilder
    private func buttons(_ bot: Agent?) -> some View {
        if let bot, draft.conversationId != nil {
            Flow {
                PillButton(text: pages.mailPage_shorter, height: 44) {
                    request(pages.mailPage_askShorter(bot.name, draft.id))
                }
                PillButton(text: pages.mailPage_formal, height: 44) {
                    request(pages.mailPage_askFormal(bot.name, draft.id))
                }
            }
        }
        Flow {
            PillButton(text: isReply ? pages.mailPage_drop : pages.mailPage_discard) { dropping = true }
            PillButton(text: pages.mailPage_send, fill: .strong) { send() }
                .disabled(conflict || busy || text.allSatisfy(\.isWhitespace))
                .accessibilityIdentifier("sendMail")
        }
    }

    private func request(_ said: String) {
        guard let conversation = draft.conversationId else { return }
        asked = draft.changedAt
        edited = nil
        graph.tell { $0.send(conversation, said) }
    }

    /// The press is the yes of the person, and what goes is what is on the screen.
    private func send() {
        guard let session = graph.session else { return }
        busy = true
        failed = ""
        let draft = draft
        let text = text
        let chase = isReply ? nil : chaseDays
        Task {
            let reason = await session.sendDraft(draft, as: text, chaseDays: chase)
            busy = false
            if let reason {
                failed = words.refused(reason)
            } else {
                gone = true
                sent()
            }
        }
    }
}

/// A new message, from one of the accounts.
struct Compose: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    @Environment(\.dismiss) var dismiss
    let graph: Graph
    let accounts: [MailAccount]
    let account: String?
    @State var from = ""
    @State var to = ""
    @State var subject = ""
    @State var text = ""
    /// Kept once made, so that a second try does not leave a copy behind.
    @State var made: String?
    @State var busy = false
    @State var failed = ""

    private var chosen: String { from.isEmpty ? account ?? accounts.first?.id ?? "" : from }

    var body: some View {
        SheetBox(title: pages.mailPage_sendTitle) {
            if accounts.count > 1 {
                FieldLabel(pages.mailPage_account)
                ForEach(accounts) { one in
                    OptionRow(text: one.name, on: one.id == chosen) { from = one.id }
                }
            }
            FieldLabel(pages.mailPage_toField)
            PillField(hint: pages.mailPage_toField, text: $to, keyboard: .emailAddress)
                .accessibilityIdentifier("mailTo")
            FieldLabel(pages.mailPage_subject)
            PillField(hint: pages.mailPage_subject, text: $subject)
            FieldLabel(pages.mailPage_text)
            PillField(hint: pages.mailPage_text, text: $text, lines: 12)
            Failure(text: failed)
        } foot: {
            Submit(text: pages.mailPage_send) { send() }
                .disabled(busy || to.allSatisfy(\.isWhitespace) || text.allSatisfy(\.isWhitespace))
        }
    }

    private func send() {
        guard let session = graph.session else { return }
        busy = true
        failed = ""
        let people = to.split(whereSeparator: { $0 == "," || $0 == ";" })
            .map { $0.trimmingCharacters(in: .whitespaces) }
            .filter { !$0.isEmpty }
        var draft: [String: Value] = [
            "account": .text(chosen), "to": .list(people.map(Value.text)), "subject": .text(subject),
            "text": .text(String(text.prefix(textMost))),
        ]
        if let made { draft["id"] = .text(made) }
        let kept = draft
        Task {
            let (id, reason) = await session.sendNewDraft(kept, chaseDays: chaseDays)
            busy = false
            made = id ?? made
            if let reason { failed = words.refused(reason) } else { dismiss() }
        }
    }
}
