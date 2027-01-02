// The personal data the bots fill forms with, the card and the words to hide (web/src/sites/DataCard.svelte
// and its dialogs).
import AnarchyShared
import SwiftUI

enum DataSheet: String, Identifiable {
    case contact, address, card, hidden

    var id: String { rawValue }
}

struct DataCard: View {
    @Environment(\.pages) private var pages
    let graph: Graph
    let kept: KeptForBots
    let reload: @MainActor () -> Void
    @State var opened: DataSheet?

    var body: some View {
        let drawn = drawing(of: .dados)
        TitledCard(art: drawn.art, tone: drawn.tone, title: title(of: .dados, pages)) {
            line(.contact, Icons.user, pages.sites_contact, pages.sites_forForms)
            line(
                .address, Icons.mapPin, pages.sites_address,
                kept.details.street.isEmpty ? pages.sites_forForms : kept.details.street)
            line(
                .card, Icons.wallet, kept.card.map { pages.sites_cardEnding($0.tail) } ?? pages.sites_card,
                pages.sites_onlyYes)
            line(.hidden, Icons.eye, pages.sites_hiddenWords, pages.sites_hiddenCount(kept.hidden.count))
            Note(pages.sites_firstTime)
        }
        .sheet(item: $opened) { sheet in
            switch sheet {
            case .contact, .address:
                DetailsSheet(graph: graph, address: sheet == .address, reload: reload, written: kept.details)
            case .card:
                CardSheet(
                    graph: graph, kept: kept.card, reload: reload,
                    typed: CardTyped(kept.card, language: graph.choices.language))
            case .hidden:
                HiddenSheet(graph: graph, hidden: kept.hidden, reload: reload)
            }
        }
    }

    private func line(_ sheet: DataSheet, _ art: Art, _ title: String, _ detail: String) -> some View {
        DetailRow(title: title, detail: detail) {
            Tile(art: art, tone: "green")
        } end: {
            Icon(art: Icons.chevronRight, ink: Tint.muted, size: 16).accessibilityHidden(true)
        }
        .opening { opened = sheet }
        .accessibilityIdentifier("data-\(sheet.rawValue)")
    }
}

private struct DetailsSheet: View {
    @Environment(\.pages) private var pages
    let graph: Graph
    let address: Bool
    let reload: @MainActor () -> Void
    @State var written: PersonalDetails

    var body: some View {
        AskingForm(
            graph: graph, title: address ? pages.sites_address : pages.sites_contact, submit: pages.sites_keepIt,
            kept: reload, commands: asked
        ) { _ in
            if address {
                field(pages.sites_street, $written.street)
                field(pages.sites_city, $written.city)
                field(pages.sites_region, $written.region)
                field(pages.sites_postcode, $written.postcode)
            } else {
                field(pages.sites_name, $written.name)
                field(pages.sites_phone, $written.phone, .phonePad)
                field(pages.sites_email, $written.email, .emailAddress)
            }
        }
    }

    private func asked() -> [Command] { [.putPersonalData(written)] }

    @ViewBuilder
    private func field(_ name: String, _ text: Binding<String>, _ keyboard: UIKeyboardType = .default) -> some View {
        FieldLabel(name)
        PillField(hint: name, text: text, keyboard: keyboard).accessibilityIdentifier(name)
    }
}

private struct CardSheet: View {
    @Environment(\.pages) private var pages
    let graph: Graph
    let kept: SavedCard?
    let reload: @MainActor () -> Void
    /// Lives only while the sheet is open: a card kept is never shown again.
    @State var typed: CardTyped
    @State var forgetting = false

    var body: some View {
        AskingForm(
            graph: graph, title: pages.sites_card, submit: pages.sites_keepIt, ready: typed.complete(kept),
            kept: reload, commands: asked
        ) { send in
            FieldLabel(pages.sites_cardNumber)
            PillField(
                hint: typed.needsNumber(kept) ? pages.sites_cardNumber : pages.keepEmpty,
                asks: pages.sites_cardNumber, text: $typed.number, keyboard: .numberPad, secret: true
            )
            .accessibilityIdentifier("cardNumber")
            field(pages.sites_holder, $typed.holder)
            field(pages.sites_expiry, $typed.expiry, "08/29", .numbersAndPunctuation)
            Pick(name: pages.sites_currency, options: cardCurrencies, chosen: typed.currency) { typed.currency = $0 }
            field(pages.sites_eachLimit, $typed.each, pages.sites_noLimit, .decimalPad)
            field(pages.sites_dayLimit, $typed.day, pages.sites_noLimit, .decimalPad)
            Note(pages.sites_limitNote)
            if kept != nil {
                PillButton(text: pages.sites_forgetCard, fill: .danger, wide: true) { forgetting = true }
                    .sheet(isPresented: $forgetting) {
                        Confirm(
                            title: pages.sites_forgetCardTitle, text: pages.sites_forgetCardText,
                            confirm: pages.sites_forgetCard
                        ) { send([.removeCard()]) }
                    }
            }
        }
    }

    private func asked() -> [Command] { typed.commands(kept) }

    @ViewBuilder
    private func field(
        _ name: String, _ text: Binding<String>, _ hint: String? = nil, _ keyboard: UIKeyboardType = .default
    ) -> some View {
        FieldLabel(name)
        PillField(hint: hint ?? name, asks: name, text: text, keyboard: keyboard).accessibilityIdentifier(name)
    }
}

private struct HiddenSheet: View {
    @Environment(\.pages) private var pages
    let graph: Graph
    let hidden: [String]
    let reload: @MainActor () -> Void
    @State var word = ""
    /// The one looked at now: each is shown only when asked for.
    @State var looked: String?

    private var typed: String { word.trimmingCharacters(in: .whitespaces) }

    var body: some View {
        AskingForm(
            graph: graph, title: pages.sites_hiddenWords, submit: pages.sites_hide, ready: !typed.isEmpty,
            kept: reload, commands: asked, closes: false
        ) { send in
            Note(pages.sites_hiddenNote)
            FieldLabel(pages.sites_wordToHide)
            PillField(hint: pages.sites_wordToHide, text: $word).accessibilityIdentifier("hiddenWord")
            ForEach(Array(hidden.enumerated()), id: \.element) { place, one in
                DetailRow(title: looked == one ? one : "••••", detail: pages.sites_hiddenOne(place + 1)) {
                    HStack(spacing: 4) {
                        PillButton(
                            text: looked == one ? pages.sites_cover : pages.sites_look, fill: .quiet, height: 44
                        ) { looked = looked == one ? nil : one }
                        PillButton(text: pages.sites_unhide, fill: .quiet, height: 44) {
                            send([.setHiddenWord(one, hide: false)])
                        }
                    }
                }
            }
        }
        // Emptied once the server has it: what was refused stays to be sent again.
        .onChange(of: hidden) { _, now in
            if now.contains(where: { $0.caseInsensitiveCompare(typed) == .orderedSame }) { word = "" }
        }
    }

    private func asked() -> [Command] { [.setHiddenWord(typed, hide: true)] }
}
