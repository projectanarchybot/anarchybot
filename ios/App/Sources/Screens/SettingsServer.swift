// The cards of the server in the settings the app draws itself, as the Android SettingsCards.kt: the limit of
// the month, the devices that are in, and the help.
import AnarchyShared
import SwiftUI

struct SpendingLimitCard: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let graph: Graph
    let settings: ServerSettings
    /// Does it and asks for the settings again.
    let change: @MainActor ([Command]) -> Void
    @State private var changing = false

    var body: some View {
        let spend = graph.team.workspace?.spend
        let language = words.locale.identifier
        Card {
            Title(pages.settingsPage_groups["limite"] ?? "", size: Letters.s16)
            Title(
                pages.amount(spend?.usedUsd ?? 0, estimated: spend?.estimated == true, locale: language),
                size: Letters.s28)
            Note(settings.limitUsd.map { pages.outOf(dollars($0, locale: language)) } ?? pages.form_noLimit)
            Note(pages.settingsPage_atLimit)
            PillButton(text: pages.settingsPage_changeLimit, wide: true) { changing = true }
                .accessibilityIdentifier("changeLimit")
        }
        .sheet(isPresented: $changing) {
            change([])
        } content: {
            LimitSheet(graph: graph, settings: settings).environment(\.isEnabled, true)
        }
    }
}

private struct LimitSheet: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    @Environment(\.dismiss) var dismiss
    let graph: Graph
    @State private var month: String
    @State private var day: String
    @State private var failed = ""
    @State private var busy = false

    init(graph: Graph, settings: ServerSettings) {
        self.graph = graph
        _month = State(initialValue: Self.written(settings.limitUsd))
        _day = State(initialValue: Self.written(settings.dayLimitUsd))
    }

    private static func written(_ amount: Double?) -> String {
        amount.map { $0 == $0.rounded() ? String(Int($0)) : String($0) } ?? ""
    }

    var body: some View {
        SheetBox(title: pages.settingsPage_groups["limite"] ?? "") {
            Failure(text: failed)
            field(pages.settingsPage_limitInDollars, $month, "monthLimit")
            field(pages.settingsPage_dayLimitInDollars, $day, "dayLimit")
            Note(pages.settingsPage_emptyIsNoLimit)
            Submit(text: words.form_save, action: save)
                .disabled(busy || limitTyped(month) == .wrong || limitTyped(day) == .wrong)
                .accessibilityIdentifier("saveLimit")
            PillButton(text: words.cancel, fill: .quiet, wide: true) { dismiss() }
        }
    }

    @ViewBuilder
    private func field(_ name: String, _ typed: Binding<String>, _ id: String) -> some View {
        Text(name).letters()
        PillField(hint: "", asks: name, text: typed, keyboard: .decimalPad)
            .accessibilityIdentifier(id)
    }

    private func amount(_ typed: String) -> Double? {
        if case .amount(let value) = limitTyped(typed) { value } else { nil }
    }

    private func save() {
        busy = true
        Task {
            failed = await graph.refused(.setLimit(amount(month)))
            if failed.isEmpty { failed = await graph.refused(.setDayLimit(amount(day))) }
            busy = false
            if failed.isEmpty { dismiss() }
        }
    }
}

private enum Ending: Identifiable {
    case device(Device)
    case link

    var id: String {
        switch self {
        case .device(let device): device.id
        case .link: ""
        }
    }
}

struct DevicesCard: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let graph: Graph
    let devices: [Device]
    /// Does it and asks for the settings again.
    let change: @MainActor ([Command]) -> Void
    @State private var ending: Ending?
    /// Said once it is done, and gone with the screen.
    @State private var ended = false
    @State private var failed = ""

    var body: some View {
        Card {
            Title(pages.settingsPage_groups["acesso"] ?? "", size: Letters.s16)
            Failure(text: failed)
            ForEach(devices) { device in row(device) }
            if graph.team.owns {
                PillButton(text: pages.access_endLink, wide: true) { ending = .link }
                    .accessibilityIdentifier("endLink")
                if ended { Note(pages.access_linkEnded) }
            }
        }
        .sheet(item: $ending) { asked in
            Group {
                switch asked {
                case .device(let device):
                    Confirm(
                        title: pages.access_endTitle(device.name), text: pages.access_endText,
                        confirm: pages.access_end
                    ) { change([.endSession(device.id)]) }
                case .link:
                    Confirm(
                        title: pages.access_endLinkTitle, text: pages.access_endLinkText,
                        confirm: pages.access_endLink
                    ) {
                        Task {
                            failed = await graph.refused(.endLink())
                            ended = failed.isEmpty
                        }
                    }
                }
            }
            .environment(\.isEnabled, true)
        }
    }

    private func row(_ device: Device) -> some View {
        let whose = graph.team.workspace?.people.first { $0.id == device.by && $0.id != graph.team.workspace?.me?.id }
        let name = whose.map { $0.name.isEmpty ? device.name : "\($0.name), \(device.name)" } ?? device.name
        return DetailRow(title: name, detail: device.current ? pages.access_now : when(device.at)) {
            if device.current {
                Tag(words.you, ink: Tint.blue)
            } else {
                PillButton(text: pages.access_end, height: 44) { ending = .device(device) }
                    .accessibilityLabel("\(pages.access_end): \(name)")
            }
        }
    }

    /// The hour of today, "ontem", or the day.
    private func when(_ at: Int64) -> String {
        if at <= 0 { return "" }
        let date = Date(timeIntervalSince1970: Double(at) / 1000)
        if Calendar.current.isDateInToday(date) { return clock(at, locale: words.locale) }
        if Calendar.current.isDateInYesterday(date) { return words.yesterday }
        return date.formatted(.dateTime.day().month().year().locale(words.locale))
    }
}

/// What the book of the settings opens.
struct HelpScreen: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    @Environment(\.openURL) var open
    let graph: Graph

    var body: some View {
        VStack(spacing: 0) {
            Header(title: pages.helpDesk_title)
            Listing(graph: graph) {
                Card(spacing: 0) {
                    SettingsRow(title: pages.helpDesk_title, note: "\(pages.helpDesk_note). \(words.app_opensOnWeb)") {
                        Icon(art: Icons.bookOpen, ink: Tint.blue, size: 28, lit: true)
                    } action: {
                        if let url = graph.web(webSettings()) { open(url) }
                    }
                    .accessibilityIdentifier("web-help")
                }
                // The store asks for it inside the app too.
                PillButton(text: pages.account_privacy, wide: true) {
                    if let url = URL(string: pages.account_privacyPage) { open(url) }
                }
                .accessibilityIdentifier("privacy")
            }
        }
    }
}
