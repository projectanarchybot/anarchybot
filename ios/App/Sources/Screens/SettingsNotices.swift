// The notices, their sounds and the help offered: web/src/settings/sections/Avisos.svelte and Sugestoes.svelte.
import AVFAudio
import AnarchyShared
import SwiftUI

struct NoticesPart: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let graph: Graph
    @State var denied = false

    var body: some View {
        if graph.team.owns {
            FromServer(graph: graph, answers: ServerSettings.self, command: .settings(), field: "settings") {
                settings, change in
                if let notices = settings.notices { LevelCard(notices: notices, change: change) }
            }
        }
        ExceptionsCard(graph: graph)
        device
        QuietCard(graph: graph)
        SoundCard(graph: graph)
    }

    private var device: some View {
        Card {
            Title(words.app_notices, size: Letters.s16)
            Text(words.app_noticesWhenAllowed).letters().foregroundStyle(Tint.muted)
            if denied { Failure(text: words.app_noticesDenied) }
            SwitchLine(
                label: words.app_noticesTurnOn,
                on: Binding(
                    get: { graph.choices.notices },
                    set: { on in
                        guard on else {
                            graph.choices.notices = false
                            Notices.forget()
                            return
                        }
                        Task {
                            let allowed = await Notices.allowed()
                            graph.choices.notices = allowed
                            denied = !allowed
                        }
                    }))
        }
    }
}

/// One level for every channel at once, and by hand what each channel is told.
private struct LevelCard: View {
    @Environment(\.pages) var pages
    let notices: ServerNotices
    let change: @MainActor ([Command]) -> Void
    /// Opened by hand, the switches stay even when what they say is one of the levels.
    @State var byHand = false
    @State var chosen = "push"

    var body: some View {
        let level = byHand ? nil : notices.level
        Card(spacing: 4) {
            Title(pages.settingsPage_groups["avisos"] ?? "", size: Letters.s16)
            connected
            row(.all, level, pages.notices_levels_all_name, pages.notices_levels_all_detail)
            row(.mine, level, pages.notices_levels_mine_name, pages.notices_levels_mine_detail)
            row(.none, level, pages.notices_levels_none_name, pages.notices_levels_none_detail)
            OptionRow(
                text: pages.notices_levels_custom_name, on: level == nil,
                detail: pages.notices_levels_custom_detail
            ) { byHand = true }
            if level == nil { switches }
        }
    }

    /// Where the notices already reach the person, each with the mark of whose it is.
    private var connected: some View {
        ForEach(notices.ways.dropFirst().filter { tied($0.way) }, id: \.way) { one in
            HStack(spacing: 10) {
                BrandMark(brand: brandOf(one.way), size: 24) { EmptyView() }
                Note(said(onChannel: one.way))
            }
            .accessibilityElement(children: .combine)
        }
    }

    private func tied(_ way: String) -> Bool {
        let chats = ["telegram": notices.bot, "whatsapp": notices.number, "slack": notices.slackBot]
        return (chats[way] ?? notices.discordBot)?.tied == true
    }

    private func said(onChannel way: String) -> String {
        switch way {
        case "telegram": pages.notices_onTelegram
        case "whatsapp": pages.notices_onWhatsapp
        default: pages.notices_onApp(said(way))
        }
    }

    private func row(_ one: NoticeLevel, _ level: NoticeLevel?, _ name: String, _ detail: String) -> some View {
        OptionRow(text: name, on: level == one, detail: detail) {
            byHand = false
            change(
                ["push", "telegram", "whatsapp", "slack", "discord"].map {
                    .setNotices(way: $0, kinds: one.kinds)
                })
        }
    }

    @ViewBuilder
    private var switches: some View {
        // Only the first chat connected has choices of its own here, as on the web.
        let ways = Array(notices.ways.prefix(2))
        let way = ways.first { $0.way == chosen } ?? ways.first
        if ways.count > 1 {
            Segmented(
                name: pages.notices_way, options: ways.map { (value: $0.way, text: said($0.way)) },
                chosen: way?.way ?? ""
            ) { chosen = $0 }
        }
        if let way {
            ForEach(rows, id: \.name) { kind, name, note in
                SwitchLine(
                    label: name,
                    on: Binding(
                        get: { way.kinds[keyPath: kind] },
                        set: { on in
                            byHand = true
                            var told = way.kinds
                            told[keyPath: kind] = on
                            change([.setNotices(way: way.way, kinds: told)])
                        }), help: note)
            }
        }
    }

    /// What a channel can be told, each with its name and what it is.
    private var rows: [(kind: WritableKeyPath<NoticeKinds, Bool> & Sendable, name: String, note: String)] {
        [
            (\.requests, pages.notices_requests, pages.notices_requestsNote),
            (\.answers, pages.notices_answers, pages.notices_answersNote),
            (\.routines, pages.notices_routines, pages.notices_routinesNote),
            (\.reminders, pages.notices_reminders, pages.notices_remindersNote),
            (\.limit, pages.notices_limit, pages.notices_limitNote),
        ]
    }

    private func said(_ way: String) -> String {
        switch way {
        case "push": pages.notices_browser
        case "telegram": "Telegram"
        case "whatsapp": "WhatsApp"
        case "slack": "Slack"
        default: "Discord"
        }
    }
}

/// The exception being changed, or one being added.
private struct Excepted: Identifiable {
    var choice: NoticeChoice?
    let id = UUID()
}

private struct ExceptionsCard: View {
    @Environment(\.pages) var pages
    let graph: Graph
    @State var open: Excepted?

    var body: some View {
        FromServer(
            graph: graph, answers: [NoticeChoice].self, command: .noticeChoices(), field: "noticeChoices"
        ) { choices, change in
            let bots = graph.team.bots
            let own = choices.compactMap { choice in
                bots.first { $0.id == choice.agentId }.map { (bot: $0, choice: choice) }
            }
            let others = bots.filter { bot in !choices.contains { $0.agentId == bot.id } }
            Card {
                Title(pages.settingsPage_groups["excecoes"] ?? "", size: Letters.s16)
                ForEach(own, id: \.bot.id) { one in
                    HStack(spacing: 10) {
                        Faced(bot: one.bot, size: 32) {
                            Text(one.bot.name).letters(Letters.s15, .semibold)
                            Note(pages.inside_aboutNames[one.choice.about] ?? "")
                        }
                        PillButton(text: pages.settingsPage_change, height: 44) {
                            open = Excepted(choice: one.choice)
                        }
                        .accessibilityLabel("\(pages.settingsPage_change): \(one.bot.name)")
                    }
                }
                if !others.isEmpty {
                    PillButton(text: pages.notices_exceptions_add, wide: true) { open = Excepted() }
                        .accessibilityIdentifier("addException")
                }
            }
            .sheet(item: $open) { one in
                ExceptionSheet(others: others, choice: one.choice) { change([$0]) }
            }
        }
    }
}

private struct ExceptionSheet: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    @Environment(\.dismiss) var dismiss
    let others: [Agent]
    let choice: NoticeChoice?
    let save: (Command) -> Void
    @State var bot = ""
    @State var about: String?

    var body: some View {
        let agentId = choice?.agentId ?? (bot.isEmpty ? others.first?.id ?? "" : bot)
        let chosen = about ?? choice?.about ?? "waiting"
        SheetBox(title: pages.inside_about) {
            if choice == nil {
                Pick(
                    name: pages.notices_exceptions_bot, options: others.map { (value: $0.id, text: $0.name) },
                    chosen: agentId
                ) { bot = $0 }
            }
            Segmented(
                name: pages.inside_about,
                options: ["all", "waiting", "nothing"].map { (value: $0, text: pages.inside_aboutNames[$0] ?? $0) },
                chosen: chosen
            ) { about = $0 }
            Note(pages.inside_aboutNote)
            Submit(text: words.form_save) { tell(.setNoticeChoice(agentId, about: chosen, exception: true)) }
                .accessibilityIdentifier("saveException")
            if choice != nil {
                PillButton(text: pages.notices_exceptions_remove, fill: .quiet, wide: true) {
                    tell(.setNoticeChoice(agentId, about: "all", exception: false))
                }
            }
        }
    }

    private func tell(_ command: Command) {
        save(command)
        dismiss()
    }
}

/// What is proposed when it is turned on: a night, every day, where the phone is.
private func night(days: [Int] = [1, 2, 3, 4, 5, 6, 7]) -> Quiet {
    Quiet(from: "22:00", to: "07:00", zone: TimeZone.current.identifier, days: days)
}

/// The hours in which the bots wait with what they have to say. Without `toggle` they are only changed.
private struct QuietCard: View {
    @Environment(\.pages) var pages
    let graph: Graph
    var toggle = true
    @State var changing = false

    var body: some View {
        FromServer(graph: graph, answers: Quiet.self, command: .quiet(), field: "quiet", nothing: night(days: [])) {
            quiet, change in
            let on = !quiet.days.isEmpty
            Card {
                if toggle {
                    SwitchLine(
                        label: pages.offering_quiet,
                        on: Binding(
                            get: { on },
                            set: { turned in
                                var set = turned ? night() : quiet
                                if !turned { set.days = [] }
                                change([.quiet(set: set)])
                            }))
                } else {
                    Title(pages.offering_quiet, size: Letters.s16)
                }
                Note(on ? pages.offering_quietDetail(quiet.from, quiet.to) : pages.offering_quietOff)
                PillButton(text: pages.settingsPage_change, height: 44) { changing = true }
                    .accessibilityLabel("\(pages.settingsPage_change): \(pages.offering_quiet)")
            }
            .sheet(isPresented: $changing) {
                HoursSheet(quiet: on ? quiet : night()) { change([.quiet(set: $0)]) }
            }
        }
    }
}

private struct HoursSheet: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    @Environment(\.dismiss) var dismiss
    let quiet: Quiet
    let save: (Quiet) -> Void
    @State var from = ""
    @State var to = ""

    var body: some View {
        SheetBox(title: pages.offering_quiet) {
            DayField(label: pages.offering_quietFrom, value: $from, hour: true)
            DayField(label: pages.offering_quietTo, value: $to, hour: true)
            Submit(text: words.form_save) {
                var set = quiet
                set.from = from
                set.to = to
                save(set)
                dismiss()
            }
            .accessibilityIdentifier("saveHours")
        }
        .onAppear {
            from = quiet.from
            to = quiet.to
        }
    }
}

/// The sound heard when a bot finishes, the same on every device of the person.
private struct SoundCard: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let graph: Graph
    @State var player: AVAudioPlayer?
    @State var failed = ""

    var body: some View {
        let chosen = graph.team.way.chime?.rawValue ?? "off"
        Card {
            Title(pages.settingsPage_groups["som"] ?? "", size: Letters.s16)
            Note(pages.notices_chimeHelp)
            Segmented(
                name: pages.settingsPage_groups["som"] ?? "",
                options: ["off", "bell", "drop", "ring"].map { (value: $0, text: pages.notices_chimes[$0] ?? $0) },
                chosen: chosen
            ) { choose(Chime(rawValue: $0)) }
            .disabled(graph.team.link != .online)
            Failure(text: failed)
        }
    }

    private func choose(_ chime: Chime?) {
        // Heard at once. A call that is on is what is being listened to.
        if let chime, graph.call == nil {
            player = try? AVAudioPlayer(data: chimeWave(chime))
            player?.play()
        }
        guard let session = graph.session else { return }
        failed = ""
        Task { failed = words.refused(await session.refusal(.way(sound: chime))) }
    }
}

/// Whether the main bot offers help by itself, how often and about what.
struct OfferPart: View {
    @Environment(\.pages) var pages
    let graph: Graph

    var body: some View {
        FromServer(graph: graph, answers: Offering.self, command: .offering(), field: "offering") {
            offering, change in
            let set: @MainActor (Offering) -> Void = { change([.offering(set: $0)]) }
            offer(offering, set)
            topics(offering, set)
        }
        QuietCard(graph: graph, toggle: false)
        Note(pages.offering_spends)
    }

    private func offer(_ offering: Offering, _ set: @escaping @MainActor (Offering) -> Void) -> some View {
        let bot = graph.team.assistantId.map { graph.team.agent($0) }
        return Card {
            HStack(spacing: 12) {
                if let bot { Faced(bot: bot, size: 40) { named(bot) } }
                Knob(label: pages.offering_title, on: offering.on) { on in
                    var one = offering
                    one.on = on
                    set(one)
                }
            }
            Segmented(
                name: pages.offering_reach,
                options: ["calm", "normal", "active"].map { (value: $0, text: reachSaid($0, pages)) },
                chosen: offering.reach
            ) { reach in
                var one = offering
                one.reach = reach
                set(one)
            }
            Note(pages.offering_howMany(offering.times))
            if offering.halved == true { Note(pages.offering_halved) }
        }
    }

    @ViewBuilder
    private func named(_ bot: Agent) -> some View {
        Text(pages.offering_ofBot(bot.name)).letters(Letters.s15, .semibold)
        Note(pages.offering_approval)
    }

    private func topics(_ offering: Offering, _ set: @escaping @MainActor (Offering) -> Void) -> some View {
        let listed = [
            ("deadlines", pages.offering_topics_deadlines_name, pages.offering_topics_deadlines_example),
            ("replies", pages.offering_topics_replies_name, pages.offering_topics_replies_example),
            ("next", pages.offering_topics_next_name, pages.offering_topics_next_example),
            ("ideas", pages.offering_topics_ideas_name, pages.offering_topics_ideas_example),
        ]
        return Card {
            Title(pages.settingsPage_groups["temas"] ?? "", size: Letters.s16)
            ForEach(listed, id: \.0) { topic, name, example in
                SwitchLine(
                    label: name,
                    on: Binding(
                        get: { offering.topics?.contains(topic) == true },
                        set: { on in
                            var one = offering
                            let others = (offering.topics ?? []).filter { $0 != topic }
                            one.topics = on ? others + [topic] : others
                            set(one)
                        }), help: example)
            }
        }
    }
}
