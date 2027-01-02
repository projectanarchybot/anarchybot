// What the forms of the pages are made of: a choice of one, the switch alone, the page of one thing and what
// begins it (web/src/ui and web/src/automations/WriteCard.svelte).
import AnarchyShared
import SwiftUI
import UIKit

/// One of several, as a field with an arrow that opens what is offered.
struct Pick: View {
    let name: String
    let options: [(value: String, text: String)]
    let chosen: String
    /// What shows before anything is chosen.
    var unchosen: String?
    /// What draws an option beside its name, where one does.
    var mark: (String) -> (art: Art, tone: String)? = { _ in nil }
    let choose: (String) -> Void
    @State var open = false

    private var shown: String { options.first { $0.value == chosen }?.text ?? "" }

    var body: some View {
        Button {
            open = true
        } label: {
            HStack(spacing: 10) {
                Text(shown.isEmpty ? unchosen ?? name : shown).letters().frame(maxWidth: .infinity, alignment: .leading)
                Icon(art: Icons.chevronDown, ink: Tint.muted, size: 16)
            }
            .padding(.horizontal, 16)
            .padding(.vertical, 8)
            .frame(minHeight: 48)
            .boxed(radius: 14, fill: Tint.field, edge: Tint.outline)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel("\(name): \(shown)")
        .sheet(isPresented: $open) {
            SheetBox(title: name) {
                ForEach(options, id: \.value) { option in
                    OptionRow(
                        text: option.text, on: option.value == chosen,
                        choose: {
                            choose(option.value)
                            open = false
                        }
                    ) {
                        if let drawn = mark(option.value) {
                            Icon(art: drawn.art, ink: tone(drawn.tone), size: 24, lit: true)
                        }
                    }
                }
            }
        }
    }
}

/// A few side by side, one of them on; with large letters they go on to the next line. `even`: the parts of one
/// control, all as wide, and one under the other with large letters.
struct Segmented: View {
    @Environment(\.dynamicTypeSize) var letters
    let name: String
    let options: [(value: String, text: String)]
    let chosen: String
    var even = false
    let choose: (String) -> Void

    var body: some View {
        Group {
            if even {
                parts
            } else {
                Flow(spacing: 6) {
                    ForEach(options, id: \.value) { option in
                        PillButton(
                            text: option.text, fill: option.value == chosen ? .strong : .outline, height: 44
                        ) { choose(option.value) }
                        .accessibilityAddTraits(option.value == chosen ? .isSelected : [])
                    }
                }
            }
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(name)
    }

    private var parts: some View {
        let layout =
            letters.isAccessibilitySize
            ? AnyLayout(VStackLayout(spacing: 4)) : AnyLayout(HStackLayout(spacing: 4))
        return layout {
            ForEach(options, id: \.value) { option in
                let on = option.value == chosen
                Button {
                    choose(option.value)
                } label: {
                    Text(option.text)
                        .letters(Letters.s15, .medium)
                        .multilineTextAlignment(.center)
                        .foregroundStyle(on ? Tint.ink : Tint.muted)
                        .padding(.horizontal, 8)
                        .padding(.vertical, 6)
                        .frame(maxWidth: .infinity, minHeight: 44)
                        .background(on ? Tint.thumb : .clear, in: Capsule())
                        .contentShape(Capsule())
                }
                .buttonStyle(.plain)
                .accessibilityAddTraits(on ? .isSelected : [])
            }
        }
        .padding(4)
        .background(Tint.field, in: RoundedRectangle(cornerRadius: 26))
    }
}

/// The switch alone, where what it turns is drawn beside it: `label` is only said.
struct Knob: View {
    let label: String
    let on: Bool
    let turn: (Bool) -> Void

    var body: some View {
        Toggle(label, isOn: Binding(get: { on }, set: { turn($0) }))
            .labelsHidden()
            .tint(Tint.blue)
            .frame(minWidth: 48, minHeight: 48)
    }
}

/// What a part of a form asks.
struct Named: View {
    let text: String

    init(_ text: String) {
        self.text = text
    }

    var body: some View {
        Text(text).letters(Letters.s15, .medium).accessibilityAddTraits(.isHeader)
    }
}

/// The face of a bot and, beside it, what is said of something of its own.
struct Faced<Said: View>: View {
    let bot: Agent
    var size = 40.0
    @ViewBuilder let said: Said

    var body: some View {
        HStack(spacing: 12) {
            BotFace(shape: bot.shape, tone: tone(bot.color), size: size)
            VStack(alignment: .leading, spacing: 2) { said }.frame(maxWidth: .infinity, alignment: .leading)
        }
    }
}

extension View {
    /// A line on the colour of a field, the whole of it to touch.
    func fieldRow() -> some View {
        padding(.horizontal, 14)
            .padding(.vertical, 8)
            .frame(minHeight: 60)
            .background(Tint.field, in: RoundedRectangle(cornerRadius: 18))
            .contentShape(Rectangle())
    }
}

/// The faces of several bots, each a little over the one before.
struct BotStack: View {
    let bots: [Agent]
    var size = 30.0

    var body: some View {
        HStack(spacing: -size * 0.18) {
            ForEach(bots) { BotFace(shape: $0.shape, tone: tone($0.color), size: size) }
        }
        .accessibilityHidden(true)
    }
}

/// What makes the thing run at once.
struct Launch {
    let label: String
    let action: () -> Void
}

/// What takes a thing away, asked about first.
struct Removal {
    let name: String
    let text: String
    let confirmed: () -> Void
}

/// The page of one thing: its name on top, what may be changed, then run, remove and save. Leaving with
/// something not saved asks first.
struct SideForm<Content: View>: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    @Environment(\.dismiss) var dismiss
    let way: Way
    let nameLabel: String
    @Binding var name: String
    let dirty: Bool
    /// Holds back saving, as while something of the form was not chosen.
    let blocked: Bool
    let failure: String
    /// Who only looks changes nothing.
    let takesPart: Bool
    let save: () -> Void
    var run: Launch?
    var removal: Removal?
    @ViewBuilder let content: Content
    @State var leaving = false
    @State var removing = false

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 4) {
                IconButton(art: Icons.chevronLeft, label: words.back, size: 44, drawn: 22) {
                    if dirty { leaving = true } else { dismiss() }
                }
                PillField(hint: nameLabel, text: $name)
                    .disabled(!takesPart)
                    .accessibilityIdentifier("formName")
            }
            .padding(.horizontal, 8)
            .padding(.vertical, 6)
            ScrollView {
                VStack(alignment: .leading, spacing: 16) {
                    Failure(text: failure)
                    content
                }
                .padding(.horizontal, 16)
                .padding(.vertical, 4)
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .scrollDismissesKeyboard(.interactively)
            if takesPart {
                Flow {
                    if let run { PillButton(text: run.label, action: run.action) }
                    if removal != nil {
                        PillButton(text: words.remove, fill: .quiet) { removing = true }
                    }
                    PillButton(text: words.form_save, fill: .strong, action: save)
                        .disabled(blocked)
                        .accessibilityIdentifier("saveForm")
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.horizontal, 16)
                .padding(.vertical, 8)
            }
        }
        .onChange(of: dirty, initial: true) { way.unsaved = dirty }
        .onDisappear { way.unsaved = false }
        .sheet(isPresented: $leaving) {
            SheetBox {
                Title(pages.form_discardTitle, size: Letters.s18)
                Text(pages.form_discardText).letters().foregroundStyle(Tint.muted)
                Submit(text: pages.form_discard) {
                    leaving = false
                    dismiss()
                }
                PillButton(text: pages.form_keepEditing, fill: .quiet, wide: true) { leaving = false }
            }
        }
        .sheet(isPresented: $removing) {
            if let removal {
                Confirm(
                    title: words.form_removeTitle(removal.name), text: removal.text,
                    confirm: words.form_removeConfirm(removal.name), action: removal.confirmed)
            }
        }
    }
}

/// One ready one to begin from.
struct Example: Identifiable {
    let id: String
    let name: String
    let detail: String
    let color: String
}

/// Ready ones to begin from. Nothing is made before "Usar", and nobody is chosen for the person.
struct Examples: View {
    @Environment(\.words) var words
    let examples: [Example]
    let use: (String) -> Void

    var body: some View {
        VStack(spacing: 12) {
            ForEach(examples) { one in
                HStack(spacing: 12) {
                    BotFace(shape: "clover", tone: tone(one.color), size: 40)
                    VStack(alignment: .leading, spacing: 2) {
                        Text(one.name).letters(Letters.s15, .semibold)
                        Note(one.detail)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    PillButton(text: words.use, height: 44) { use(one.id) }
                        .accessibilityLabel(words.useNamed(one.name))
                }
                .padding(.horizontal, 14)
                .padding(.vertical, 6)
                .frame(minHeight: 72)
                .background(Tint.field, in: RoundedRectangle(cornerRadius: 22))
            }
        }
    }
}

/// What a sentence made, as it is read before being used: who does it, when and what.
struct Told {
    let agentId: String
    let line: String
    let does: String
}

/// A sentence that fills the form below, to be seen and changed before anything is on.
struct WriteCard: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let graph: Graph
    /// `routine` or `automation`.
    let what: String
    let hint: String
    let told: (Value) -> Told?
    let use: (Value) -> Void
    @State var sentence = ""
    @State var filled: Value?
    @State var failure = ""
    @State var busy = false

    private var said: String { String(sentence.trimmingCharacters(in: .whitespacesAndNewlines).prefix(500)) }

    var body: some View {
        Card {
            PillField(hint: hint, text: $sentence)
                .onSubmit(write)
            PillButton(text: busy ? pages.write_title : pages.write_label, height: 44, action: write)
                .disabled(busy || said.isEmpty)
            Failure(text: failure)
            if let filled, let shown = told(filled) {
                let bot = graph.team.agent(shown.agentId)
                Faced(bot: bot, size: 36) {
                    Text(shown.does).letters(Letters.s15, .semibold)
                    Note("\(bot.name) · \(shown.line)")
                }
                Note(pages.write_before)
                PillButton(text: pages.write_use, height: 44) {
                    use(filled)
                    self.filled = nil
                    sentence = ""
                }
            }
        }
    }

    private func write() {
        let asked = said
        guard !asked.isEmpty, !busy, let session = graph.session else { return }
        filled = nil
        failure = ""
        busy = true
        Task {
            let (form, reason) = await session.filled(what, from: asked)
            busy = false
            filled = form
            failure = words.refused(reason)
        }
    }
}

/// The address of one called from outside, and its secret, shown once; a new one is asked about first.
struct CallAddressPart: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let address: CallAddress?
    /// Saved as it is, so that an address can be made for it.
    let ready: Bool
    /// Whether the server is reached from outside.
    let reachable: Bool
    let make: () -> Void
    @State var replacing = false

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            if let address {
                Card {
                    Note(pages.routinesPage_shownOnce, ink: Tint.orangeInk)
                    kept(pages.routinesPage_address, address.url)
                    kept(pages.routinesPage_secret, address.secret)
                }
                .privacySensitive()
            } else if ready {
                PillButton(text: pages.routinesPage_newAddress) { replacing = true }
            } else {
                Note(pages.routinesPage_saveFirst)
            }
            if !reachable { Note(pages.routinesPage_onlyHere, ink: Tint.orangeInk) }
        }
        .sheet(isPresented: $replacing) {
            SheetBox {
                Title(pages.routinesPage_newAddressTitle, size: Letters.s18)
                Text(pages.routinesPage_newAddressText).letters().foregroundStyle(Tint.muted)
                Submit(text: pages.routinesPage_newAddress) {
                    replacing = false
                    make()
                }
                PillButton(text: words.cancel, fill: .quiet, wide: true) { replacing = false }
            }
        }
    }

    /// Something to be taken to the service that calls, by a button.
    @ViewBuilder
    private func kept(_ label: String, _ text: String) -> some View {
        Note(label)
        HStack(spacing: 8) {
            Text(text).letters(Letters.s13, mono: true).lineLimit(3).frame(maxWidth: .infinity, alignment: .leading)
            IconButton(art: Icons.copy, label: "\(pages.people_copy): \(label)", size: 44) {
                copyHere(text)
            }
        }
    }
}

/// What lets somebody in or calls something is copied to this device only, not to the others of the person.
func copyHere(_ text: String) {
    UIPasteboard.general.setItems([["public.utf8-plain-text": text]], options: [.localOnly: true])
}

extension Words {
    /// What is said of a refusal of the server, nothing when there was none.
    func refused(_ reason: String?) -> String {
        reason.map { refusal[$0] ?? $0 } ?? ""
    }
}

extension Graph {
    /// A new address to call a routine or an automation at, or why there is none.
    func newAddress(_ id: String, _ words: any Words) async -> (CallAddress?, String) {
        guard let session else { return (nil, "") }
        let (made, reason) = await session.callAddress(id)
        return (made, words.refused(reason))
    }
}

/// The page of one thing, drawn once what it is opened from is known and what it begins with was found; it
/// leaves when that was removed here or elsewhere.
struct OnePage<From, Opened, Content: View>: View {
    @Environment(\.dismiss) var dismiss
    let from: From?
    let ask: () -> Void
    let begin: () -> Opened?
    @ViewBuilder let content: (From, Opened) -> Content
    @State var opened: Opened?

    var body: some View {
        Group {
            if let from, let opened {
                content(from, opened)
            } else {
                VStack {
                    Header(title: "")
                    ProgressView()
                    Spacer()
                }
            }
        }
        .task(id: from != nil) {
            if from == nil { ask() }
            guard opened == nil else { return }
            if let found = begin() {
                opened = found
            } else if from != nil {
                dismiss()
            }
        }
    }
}
