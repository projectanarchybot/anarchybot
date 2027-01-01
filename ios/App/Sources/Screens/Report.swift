// Reporting an answer of a bot to who takes care of the server, and leaving the server for good
// (web/src/conversation/ReportDialog.svelte and web/src/settings).
import AnarchyShared
import SwiftUI

/// Characters the server takes of what is written about an answer.
private let noteMost = 500

struct ReportSheet: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    @Environment(\.dismiss) var dismiss
    let graph: Graph
    let conversationId: String
    let messageId: String
    @State var reason = "offensive"
    @State var note = ""
    @State var answer = false
    @State var sending = false
    @State var sent = false
    @State var failed = ""

    /// Not knowing, the sheet says what it says of a server that sends nothing on.
    private var onward: Bool { graph.team.answer(Questions.reportsOnward) == true }

    var body: some View {
        SheetBox(title: pages.report_menu) {
            if sent {
                Text(pages.report_sent).letters()
                    .onAppear { AccessibilityNotification.Announcement(pages.report_sent).post() }
            } else {
                form
            }
        } foot: {
            VStack(spacing: 8) {
                if sent {
                    PillButton(text: words.close, wide: true) { dismiss() }
                } else {
                    Submit(text: pages.report_send, action: send)
                        .disabled(sending)
                        .accessibilityIdentifier("reportSend")
                    PillButton(text: words.cancel, fill: .quiet, wide: true) { dismiss() }
                }
            }
        }
        .task { graph.tell { $0.read(Questions.reportsOnward) } }
    }

    @ViewBuilder private var form: some View {
        Text(onward ? pages.report_whoOnward : pages.report_who).letters(Letters.s13).foregroundStyle(Tint.muted)
        FieldLabel(pages.report_why)
        VStack(spacing: 0) {
            ForEach(pages.report_reasons.pairs, id: \.key) { key, label in
                OptionRow(text: label, on: reason == key) { reason = key }
            }
        }
        PillField(hint: "", asks: pages.report_more, text: $note, lines: 3)
            .onChange(of: note) { if note.count > noteMost { note = String(note.prefix(noteMost)) } }
            .accessibilityIdentifier("reportNote")
        Text(pages.report_more).letters(Letters.s13).foregroundStyle(Tint.muted).accessibilityHidden(true)
        if onward { SwitchLine(label: pages.report_alsoAnswer, on: $answer) }
        Failure(text: failed)
    }

    private func send() {
        guard let session = graph.session else { return }
        sending = true
        failed = ""
        let written = note.trimmingCharacters(in: .whitespacesAndNewlines)
        let also = onward && answer
        Task {
            if let why = await session.report(
                conversationId, messageId: messageId, reason: reason, note: written, answer: also)
            {
                // What was written stays, to be sent again.
                failed = words.refusal[why] ?? why
            } else {
                sent = true
            }
            sending = false
        }
    }
}

/// Leaving this server for good, with what that takes and what stays.
struct AccountCard: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let graph: Graph
    @State var sure = false
    @State var failed = ""

    var body: some View {
        Card {
            Title(pages.account_erase, size: Letters.s16)
            Text(pages.account_erased).letters(Letters.s13).foregroundStyle(Tint.muted)
            Text(pages.account_kept).letters(Letters.s13).foregroundStyle(Tint.muted)
            Failure(text: failed)
            PillButton(text: pages.account_erase, wide: true) { sure = true }
                .accessibilityIdentifier("eraseAccount")
        }
        .sheet(isPresented: $sure) {
            Confirm(
                title: pages.account_sure, text: "\(pages.account_erased) \(pages.account_kept)",
                confirm: pages.account_erase, action: erase)
        }
    }

    private func erase() {
        guard let session = graph.session else { return }
        failed = ""
        Task {
            if let why = await session.eraseAccount() {
                failed = words.refusal[why] ?? why
            } else {
                graph.leave()
            }
        }
    }
}
