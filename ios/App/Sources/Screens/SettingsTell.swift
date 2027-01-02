// Telling another app when something of the person ends, and the last times it was told
// (web/src/ties/TellCard.svelte and TellDialog.svelte).
import AnarchyShared
import SwiftUI

/// A line among the channels, which opens what is told and the last times.
struct TellRow: View {
    @Environment(\.words) private var words
    @Environment(\.pages) private var pages
    let graph: Graph
    /// Never holds the key, which only the sheet that made it has.
    @State var tell: Tell?
    @State var failed = ""
    @State var open = false

    var body: some View {
        let name = pages.settingsPage_groups["sistema"] ?? ""
        // A stack, and not a group: a group with nothing in it never appears, and so never asks.
        VStack(spacing: 4) {
            if let tell {
                SettingsRow(
                    title: name,
                    note: tell.telling.map { pages.ties_tell_to($0.host) } ?? pages.notices_notConnected
                ) { open = true }
                .accessibilityIdentifier("otherApp")
            } else if !failed.isEmpty {
                Failure(text: failed)
                PillButton(text: words.app_version_again, height: 44) { Task { await ask(.tell()) } }
            }
        }
        .task(id: graph.team.link == .online) { await ask(.tell()) }
        .sheet(isPresented: $open) {
            TellSaid(graph: graph, tell: tell, failed: failed, told: keep) { command in
                Task { await ask(command) }
            }
        }
    }

    private func ask(_ command: Command) async {
        let (found, reason): (Tell?, String) = await graph.answered(command, "tell")
        if let found { keep(found) }
        failed = reason
    }

    private func keep(_ found: Tell) {
        var kept = found
        kept.key = nil
        tell = kept
    }
}

private struct TellSaid: View {
    @Environment(\.words) private var words
    @Environment(\.pages) private var pages
    @Environment(\.dismiss) private var dismiss
    let graph: Graph
    let tell: Tell?
    let failed: String
    let told: (Tell) -> Void
    let send: (Command) -> Void
    @State var editing = false

    var body: some View {
        SheetBox(title: pages.settingsPage_groups["sistema"] ?? "") {
            Failure(text: failed)
            if let telling = tell?.telling {
                DetailRow(title: pages.ties_tell_to(telling.host), detail: of(telling)) { EmptyView() }
            } else {
                Note(pages.ties_tell_help)
            }
            PillButton(text: pages.ties_tell_setUp, wide: true) { editing = true }
                .accessibilityIdentifier("setUpTell")
            if tell?.telling != nil { calls }
            PillButton(text: words.close, fill: .quiet, wide: true) { dismiss() }
        }
        .sheet(isPresented: $editing) { TellSheet(graph: graph, kept: tell?.telling, told: told) }
    }

    private func of(_ telling: TellingTo) -> String {
        [
            telling.routines ? pages.ties_tell_of_routines : nil,
            telling.flows ? pages.ties_tell_of_flows : nil,
            telling.requests ? pages.ties_tell_of_requests : nil,
        ]
        .compactMap { $0 }.joined(separator: ", ")
    }

    @ViewBuilder
    private var calls: some View {
        let made = tell?.calls ?? []
        Heading(pages.ties_tell_calls)
        if made.isEmpty { Note(pages.ties_tell_none) }
        ForEach(made) { call in
            let ended = pages.ties_tell_results[call.result]
            let how = [ended, pages.ties_tell_states[call.state], words.writtenAt(call.at)]
            DetailRow(
                title: "\(pages.ties_tell_kinds[call.kind] ?? ""): \(call.name)",
                detail: how.compactMap { $0 }.joined(separator: " · "), wrong: call.state == "failed"
            ) {
                if call.state != "waiting" {
                    PillButton(text: pages.ties_tell_again, height: 44) { send(.sendTellAgain(call.id)) }
                        .accessibilityLabel("\(pages.ties_tell_again): \(call.name)")
                }
            }
        }
    }
}

private struct TellSheet: View {
    @Environment(\.words) private var words
    @Environment(\.pages) private var pages
    @Environment(\.dismiss) private var dismiss
    let graph: Graph
    let kept: TellingTo?
    let told: (Tell) -> Void
    @State var link = ""
    @State var routines = true
    @State var flows = true
    @State var requests = true
    /// Shown the one time it comes, and kept nowhere else.
    @State var key: String?
    @State var failed = ""
    @State var stopping = false
    @State var sending = false

    private var typed: String { link.trimmingCharacters(in: .whitespacesAndNewlines) }

    var body: some View {
        SheetBox(title: pages.ties_tell_title) {
            Failure(text: failed)
            if let key {
                shown(key)
            } else {
                form
            }
        }
        .onAppear {
            guard let kept else { return }
            routines = kept.routines
            flows = kept.flows
            requests = kept.requests
        }
        .sheet(isPresented: $stopping) {
            Confirm(
                title: pages.ties_tell_stopTitle, text: pages.ties_tell_stopText, confirm: pages.ties_tell_stop
            ) { send(.removeTell()) }
        }
    }

    @ViewBuilder
    private func shown(_ key: String) -> some View {
        Text(pages.ties_tell_key).letters(Letters.s15, .medium)
        Text(key).letters(Letters.s13, mono: true).privacySensitive()
        Note(pages.ties_tell_keyHelp)
        PillButton(text: pages.people_copy, wide: true) { copyHere(key) }
        PillButton(text: words.close, fill: .quiet, wide: true) { dismiss() }
    }

    @ViewBuilder
    private var form: some View {
        Note(pages.ties_tell_help)
        PillField(
            hint: kept == nil ? pages.ties_tell_link : pages.ties_tell_keep, asks: pages.ties_tell_link, text: $link,
            keyboard: .URL
        )
        .accessibilityIdentifier("tellLink")
        SwitchLine(label: pages.ties_tell_of_routines, on: $routines)
        SwitchLine(label: pages.ties_tell_of_flows, on: $flows)
        SwitchLine(label: pages.ties_tell_of_requests, on: $requests)
        Submit(text: words.form_save) { save(newKey: false) }
            .disabled(sending || kept == nil && typed.isEmpty)
            .accessibilityIdentifier("saveTell")
        if kept != nil {
            PillButton(text: pages.ties_tell_newKey, fill: .quiet, wide: true) { save(newKey: true) }
            PillButton(text: pages.ties_tell_stop, fill: .danger, wide: true) { stopping = true }
        }
        PillButton(text: words.cancel, fill: .quiet, wide: true) { dismiss() }
    }

    private func save(newKey: Bool) {
        send(
            .putTell(
                link: typed.isEmpty ? nil : typed, routines: routines, flows: flows, requests: requests,
                newKey: newKey))
    }

    private func send(_ command: Command) {
        sending = true
        Task {
            let (found, reason): (Tell?, String) = await graph.answered(command, "tell")
            sending = false
            failed = reason
            guard let found else { return }
            told(found)
            key = found.key
            if found.key == nil { dismiss() }
        }
    }
}
