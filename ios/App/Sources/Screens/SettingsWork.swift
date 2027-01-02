// How the bots work and what runs now (web/src/settings/general/PaceCard.svelte and RunningCard.svelte), and what
// is kept for the person when the limit is short (web/src/settings/TightCard.svelte).
import AnarchyShared
import SwiftUI

/// What can be chosen at once is the number of the machine.
private let automatic = "auto"
/// The parts of the limit that can be kept, and the percent left from which the spare one comes in.
private let keptParts = [0, 10, 20, 30, 50]
private let spareFrom = [0, 5, 10, 20]

struct PaceCards: View {
    @Environment(\.pages) private var pages
    let graph: Graph

    var body: some View {
        FromServer(graph: graph, answers: General.self, command: .general(), field: "general") { general, change in
            VStack(alignment: .leading, spacing: 14) {
                if let pace = general.pace { PaceCard(graph: graph, pace: pace, change: change) }
                running(general.running, change)
            }
        }
    }

    private func running(_ programs: [RunningProgram], _ change: @escaping @MainActor ([Command]) -> Void)
        -> some View
    {
        let drawn = drawing(of: .rodando)
        return TitledCard(art: drawn.art, tone: drawn.tone, title: title(of: .rodando, pages)) {
            if programs.isEmpty { Note(pages.general_nothingRunning) }
            ForEach(programs) { program in
                let bot = program.agentId.map { graph.team.agent($0) }
                DetailRow(
                    title: program.command,
                    detail: pages.general_runningSince(bot?.name ?? pages.general_aBot, lasting(program.seconds))
                ) {
                    if let bot {
                        BotFace(shape: bot.shape, tone: tone(bot.color), size: 36)
                    } else {
                        Tile(art: Icons.play, tone: "field")
                    }
                } end: {
                    PillButton(text: pages.general_stop, height: 44) { change([.stopProgram(program.pid)]) }
                        .accessibilityLabel(pages.general_stopNamed(program.command))
                }
            }
        }
    }
}

private struct PaceCard: View {
    @Environment(\.pages) private var pages
    let graph: Graph
    let pace: WorkPace
    let change: @MainActor ([Command]) -> Void
    @State var choosing = false

    var body: some View {
        let drawn = drawing(of: .ritmo)
        TitledCard(art: drawn.art, tone: drawn.tone, title: title(of: .ritmo, pages)) {
            let detail =
                pace.atOnce.map { pages.general_botsAtOnce($0) }
                ?? "\(pages.general_automatic), \(pace.automatic)"
            DetailRow(title: pages.general_atOnce, detail: detail) {
                PillButton(text: pages.tight_change, height: 44) { choosing = true }
                    .accessibilityLabel(pages.general_changeAtOnce)
                    .accessibilityIdentifier("changeAtOnce")
            }
            line(pages.general_planFirst, pages.general_planFirstHelp, pace.planFirst) { $0.planFirst = $1 }
            line(pages.general_learns, pages.general_learnsHelp, pace.learns) { $0.learns = $1 }
            line(pages.general_outside, pages.general_outsideHelp, pace.outsideOnTouch) { $0.outsideOnTouch = $1 }
            line(pages.general_shortcuts, pages.general_shortcutsHelp, pace.shortcuts) { $0.shortcuts = $1 }
        }
        .sheet(isPresented: $choosing) {
            ChoosingSheet(
                title: pages.general_atOnce, ask: pages.general_atOnceAsk,
                options: [(value: automatic, text: pages.general_automatic)]
                    + paceCounts(pace.atOnce).map { (value: String($0), text: String($0)) },
                chosen: pace.atOnce.map(String.init) ?? automatic
            ) { chosen in
                var next = pace
                next.atOnce = Int(chosen)
                change([.setPace(next)])
            }
        }
    }

    private func line(
        _ label: String, _ help: String, _ on: Bool, _ set: @escaping @MainActor (inout WorkPace, Bool) -> Void
    ) -> some View {
        SwitchLine(
            label: label,
            on: Binding(
                get: { on },
                set: {
                    var next = pace
                    set(&next, $0)
                    change([.setPace(next)])
                }),
            help: help
        )
    }
}

/// One of a few, kept when the person says so.
private struct ChoosingSheet: View {
    @Environment(\.words) private var words
    @Environment(\.dismiss) private var dismiss
    let title: String
    let ask: String
    let options: [(value: String, text: String)]
    @State var chosen: String
    let keep: (String) -> Void

    var body: some View {
        SheetBox(title: title) {
            Note(ask)
            Segmented(name: title, options: options, chosen: chosen) { chosen = $0 }
            Submit(text: words.form_save) {
                keep(chosen)
                dismiss()
            }
            .accessibilityIdentifier("keep")
            PillButton(text: words.cancel, fill: .quiet, wide: true) { dismiss() }
        }
    }
}

struct TightCard: View {
    @Environment(\.pages) private var pages
    let graph: Graph
    let settings: ServerSettings
    let change: @MainActor ([Command]) -> Void
    @State var keeping = false
    @State var sparing = false

    private var models: Models? { graph.team.workspace?.models }

    var body: some View {
        let drawn = drawing(of: .aperto)
        let kept = settings.keptPercent ?? 0
        TitledCard(art: drawn.art, tone: drawn.tone, title: title(of: .aperto, pages)) {
            DetailRow(
                title: pages.tight_keep, detail: kept == 0 ? pages.tight_keepingNothing : pages.tight_keeping(kept)
            ) {
                PillButton(text: pages.tight_change, height: 44) { keeping = true }
                    .accessibilityLabel(pages.tight_changeKept)
                    .accessibilityIdentifier("changeKept")
            }
            DetailRow(title: pages.tight_spare, detail: spareSaid) {
                PillButton(text: pages.tight_change, height: 44) { sparing = true }
                    .accessibilityLabel(pages.tight_changeSpare)
                    .accessibilityIdentifier("changeSpare")
            }
            Note(pages.tight_waits)
        }
        .sheet(isPresented: $keeping) {
            ChoosingSheet(
                title: pages.tight_keep, ask: pages.tight_keepAsk,
                options: keptParts.map { (value: String($0), text: $0 == 0 ? pages.tight_nothing : "\($0)%") },
                chosen: String(kept)
            ) { chosen in
                change([.setKeptPercent(Int(chosen) ?? 0)])
            }
        }
        .sheet(isPresented: $sparing) {
            SpareSheet(
                graph: graph, had: settings.spare, change: change,
                engine: settings.spare?.engine ?? "codex",
                model: settings.spare?.model ?? models?.codex.first ?? "", from: settings.spareAt ?? 0)
        }
    }

    private var spareSaid: String {
        guard let spare = settings.spare else { return pages.tight_noSpareNow }
        // The model of a service is told by the name the person gave the service.
        let listed = models.map { modelChoices($0, runner: spare.engine, model: spare.model, ownChoice: "") }
        let own = listed?.first { $0.value == spare.model }?.text ?? spare.model
        let name = own.contains(" · ") ? own : "\(engineNames[spare.engine] ?? spare.engine), \(own)"
        let at = settings.spareAt ?? 0
        return at == 0 ? pages.tight_answers(name) : pages.tight_answersFrom(name, at)
    }
}

private struct SpareSheet: View {
    @Environment(\.words) private var words
    @Environment(\.pages) private var pages
    @Environment(\.dismiss) private var dismiss
    let graph: Graph
    let had: SpareModel?
    let change: @MainActor ([Command]) -> Void
    @State var engine: String
    @State var model: String
    @State var from: Int

    var body: some View {
        let models = graph.team.workspace?.models
        SheetBox(title: pages.tight_spare) {
            Note(pages.tight_spareAsk)
            Segmented(
                name: pages.tight_spare,
                options: ["claude", "codex"].map { (value: $0, text: engineNames[$0] ?? $0) }, chosen: engine
            ) { chosen in
                engine = chosen
                model = (chosen == "claude" ? models?.claude.first : models?.codex.first) ?? ""
            }
            if let models {
                Pick(
                    name: pages.tight_spare,
                    options: modelChoices(models, runner: engine, model: model, ownChoice: ""), chosen: model
                ) { model = $0 }
            }
            Named(pages.tight_from)
            Segmented(
                name: pages.tight_from,
                options: spareFrom.map { (value: String($0), text: $0 == 0 ? pages.tight_atTheEnd : "\($0)%") },
                chosen: String(from)
            ) { from = Int($0) ?? 0 }
            Submit(text: words.form_save) { send(SpareModel(engine: engine, model: model)) }
                .disabled(model.isEmpty)
                .accessibilityIdentifier("keep")
            if had != nil {
                PillButton(text: pages.tight_without, fill: .quiet, wide: true) { send(nil) }
            }
            PillButton(text: words.cancel, fill: .quiet, wide: true) { dismiss() }
        }
    }

    private func send(_ spare: SpareModel?) {
        change([.setSpare(spare, at: from)])
        dismiss()
    }
}
