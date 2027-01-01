// Linking a calendar, and those already linked (web/src/linking/LinkCalendar.svelte).
import AnarchyShared
import SwiftUI

struct CalendarLink: View {
    @Environment(\.words) var words
    @Environment(\.dismiss) var dismiss
    let graph: Graph
    let calendars: [LinkedCalendar]
    /// Whether one is already linked, so that going back shows the days.
    let linked: Bool
    let askForHelp: () -> Void
    let done: () -> Void
    /// A calendar was linked here.
    let added: () -> Void
    /// Only in the advanced mode: a calendar that is read alone, by the address it gives.
    @State var reading = false
    // A password is typed here: none of this is kept on the device.
    @State var address = ""
    @State var user = ""
    @State var password = ""
    @State var how = false
    @State var busy = false
    @State var failed = ""
    /// The server looked and found no calendar of this account.
    @State var lost = false
    @State var unlinking: LinkedCalendar?

    var body: some View {
        VStack(spacing: 0) {
            Header(title: words.linking_calendarTitle, back: { if linked { done() } else { dismiss() } })
            ScrollView {
                VStack(alignment: .leading, spacing: 14) {
                    if let look = appLooks["agenda"] {
                        Icon(art: look.icon, ink: tone(look.color), size: 64, lit: true)
                    }
                    Text(words.linking_calendarNote).letters().foregroundStyle(Tint.muted)
                    if !graph.team.watches { form }
                }
                .padding(.horizontal, 16)
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .scrollDismissesKeyboard(.interactively)
            if !graph.team.watches { foot }
        }
        .sheet(item: $unlinking) { one in
            Confirm(
                title: words.linking_removeTitle(one.name), text: words.linking_removeText,
                confirm: words.linking_remove(one.name)
            ) { put(.removeCalendar(one.id)) }
        }
    }

    @ViewBuilder
    private var form: some View {
        if !calendars.isEmpty { FieldLabel(words.linking_linked) }
        ForEach(calendars) { one in
            Card(radius: 20) {
                HStack(spacing: 12) {
                    VStack(alignment: .leading, spacing: 0) {
                        Text(one.name).letters(Letters.s15, .semibold).lineLimit(1)
                        Text(one.host).letters(Letters.s13).foregroundStyle(Tint.muted).lineLimit(1)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    // What is said is the calendar, never where it is kept.
                    .accessibilityElement(children: .ignore)
                    .accessibilityLabel(one.name)
                    PillButton(text: words.linking_unlink, height: 44) { unlinking = one }
                }
                if let error = one.error {
                    Text(words.linking_errors[error] ?? error).letters(Letters.s13).foregroundStyle(Tint.orangeInk)
                    PillButton(text: words.linking_retry, fill: .quiet, height: 44) { put(.refreshCalendars()) }
                }
            }
        }
        Failure(text: failed)
        if lost { PillButton(text: words.linking_askBot, height: 44, action: askForHelp) }
        if byAddress {
            FieldLabel(words.linking_address)
            PillField(hint: words.linking_address, text: $address, keyboard: .URL)
                .accessibilityIdentifier("calendarAddress")
            FieldLabel(words.linking_addressHelp)
        } else {
            FieldLabel(words.linking_user)
            PillField(hint: words.linking_user, text: $user, keyboard: .emailAddress)
                .accessibilityIdentifier("calendarUser")
            FieldLabel(words.linking_password)
            PillField(hint: words.linking_password, text: $password, secret: true)
            FieldLabel(words.linking_passwordHelp)
            PillButton(text: words.linking_how, fill: .quiet, height: 44) { how.toggle() }
            if how { FieldLabel(words.linking_howText) }
        }
    }

    private var byAddress: Bool { reading && graph.team.advanced }

    private var foot: some View {
        let filled =
            byAddress ? !address.allSatisfy(\.isWhitespace) : !user.allSatisfy(\.isWhitespace) && !password.isEmpty
        return VStack(spacing: 8) {
            Submit(text: busy ? words.linking_linking : words.linking_link) { link() }
                .disabled(!filled || busy)
            if graph.team.advanced {
                PillButton(text: reading ? words.linking_back : words.linking_byLink, fill: .quiet, wide: true) {
                    reading.toggle()
                }
            }
        }
        .padding(EdgeInsets(top: 12, leading: 16, bottom: 20, trailing: 16))
    }

    /// With the e-mail and the password, the server finds where the calendar is by itself.
    private func link() {
        let read = byAddress ? address.trimmingCharacters(in: .whitespacesAndNewlines) : ""
        var calendar: [String: Value] = ["kind": .text(byAddress ? "ics" : "caldav"), "address": .text(read)]
        if !byAddress {
            calendar["user"] = .text(user)
            calendar["password"] = .text(password)
        }
        put(.addCalendar(calendar), then: added)
    }

    private func put(_ command: Command, then: @escaping () -> Void = {}) {
        guard let session = graph.session else { return }
        busy = true
        failed = ""
        lost = false
        Task {
            let reason = await session.refusal(command)
            busy = false
            if let reason {
                lost = !byAddress && reason == "missing"
                failed = lost ? words.linking_calendarNotFound : words.refusal[reason] ?? words.linking_failed
            } else {
                graph.tell { $0.read(Questions.calendars) }
                then()
            }
        }
    }
}
