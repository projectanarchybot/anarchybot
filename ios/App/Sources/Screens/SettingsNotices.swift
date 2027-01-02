// The notices, their sounds and the help offered: web/src/settings/sections/Avisos.svelte and Sugestoes.svelte.
import AVFAudio
import AnarchyShared
import SwiftUI

struct NoticesPart: View {
    let graph: Graph
    /// What the button on top tried, and why it could not be.
    let trials: [Trial]
    let untried: String

    var body: some View {
        if graph.team.owns {
            FromServer(graph: graph, answers: ServerSettings.self, command: .settings(), field: "settings") {
                settings, change in
                if let notices = settings.notices { LevelCard(notices: notices, change: change) }
            }
        }
        ChannelsCard(graph: graph, trials: trials, untried: untried)
        Card(spacing: 4) {
            QuietRow(graph: graph)
            Divider()
            SoundRow(graph: graph)
            Divider()
            ExceptionsRow(graph: graph)
        }
    }
}

/// This phone first, and then the chats notices may go to.
private struct ChannelsCard: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    @Environment(\.openURL) var open
    let graph: Graph
    let trials: [Trial]
    let untried: String
    @State var denied = false
    @State var opened: ChatOpened?

    var body: some View {
        Card(spacing: 4) {
            Title(pages.settingsPage_groups["onde"] ?? "", size: Letters.s16)
            if denied { Refused(text: words.app_noticesDenied) }
            thisPhone
            FromServer(graph: graph, answers: ServerSettings.self, command: .settings(), field: "settings") {
                settings, change in
                if let notices = settings.notices {
                    chats(notices)
                        .sheet(item: $opened) { chat in ChatSheet(graph: graph, way: chat.id) }
                        // What was done there is asked again.
                        .onChange(of: opened == nil) { _, closed in
                            if closed { change([]) }
                        }
                }
            }
            if graph.team.who.participates { TellRow(graph: graph) }
            tried
        }
    }

    private var thisPhone: some View {
        SwitchLine(
            label: pages.notices_thisPhone,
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
                }), help: graph.choices.notices ? pages.notices_on : pages.notices_off
        )
        .accessibilityIdentifier("noticesThisPhone")
    }

    private func chats(_ notices: ServerNotices) -> some View {
        let owns = graph.team.owns
        let more = graph.team.who.advanced
        // Whoever is not the owner sees what is already connected, to tie their own chat.
        let shown = chatWays.filter { way in
            owns && (way == "telegram" || (way == "whatsapp" && more)) || notices.chat(of: way) != nil
        }
        return VStack(spacing: 4) {
            ForEach(shown, id: \.self) { way in
                let chat = notices.chat(of: way)
                let stands =
                    chat.map { $0.tied && $0.error == nil ? pages.models_connected : pages.notices_waitingChat }
                    ?? pages.notices_notConnected
                // Where keys are to be typed, which only the owner has, it is done on the web.
                let here = chat != nil || (way == "telegram" && notices.link != nil)
                SettingsRow(title: channelName(way), note: here ? stands : words.app_opensOnWeb) {
                    BrandMark(brand: brandOf(way), size: 28) { EmptyView() }
                } action: {
                    if here {
                        opened = ChatOpened(id: way)
                    } else if let url = graph.web(webSettings(SettingsSection.avisos.rawValue)) {
                        open(url)
                    }
                }
                .accessibilityHint(here ? "" : words.app_opensBrowser)
                .accessibilityIdentifier("chat-\(way)")
            }
        }
    }

    @ViewBuilder
    private var tried: some View {
        Failure(text: untried)
        ForEach(trials, id: \.way) { one in
            let line = said(one)
            Note(line, ink: one.why == nil ? Tint.muted : Tint.orangeInk)
                .onAppear { AccessibilityNotification.Announcement(line).post() }
        }
    }

    private func said(_ trial: Trial) -> String {
        let place = trial.way == "push" ? (trial.here ? "here" : "other") : trial.way
        let at = pages.notices_places[place] ?? ""
        guard let why = trial.why else { return pages.notices_arrived(at) }
        return pages.notices_missed(at, pages.notices_missedWhy[why] ?? why)
    }
}

struct ChatOpened: Identifiable {
    let id: String
}

/// The chats a notice may go to, in the order they are listed.
let chatWays = ["telegram", "whatsapp", "slack", "discord"]

/// A channel by its own name, which no language changes.
func channelName(_ way: String) -> String {
    switch way {
    case "telegram": "Telegram"
    case "whatsapp": "WhatsApp"
    case "slack": "Slack"
    default: "Discord"
    }
}

extension ServerNotices {
    /// The chat of a channel, where the server has one.
    func chat(of way: String) -> Tied? {
        switch way {
        case "telegram": bot
        case "whatsapp": number
        case "slack": slackBot
        case "discord": discordBot
        default: nil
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
            row(.all, level)
            Divider()
            row(.mine, level)
            Divider()
            row(.none, level)
            Divider()
            OptionRow(
                text: pages.notices_levels_name["custom"] ?? "", on: level == nil,
                detail: pages.notices_levels_detail["custom"] ?? ""
            ) { byHand = true }
            .accessibilityIdentifier("level-custom")
            if level == nil { switches }
        }
    }

    private func row(_ one: NoticeLevel, _ level: NoticeLevel?) -> some View {
        OptionRow(
            text: pages.notices_levels_name[one.rawValue] ?? "", on: level == one,
            detail: pages.notices_levels_detail[one.rawValue] ?? ""
        ) {
            byHand = false
            change(
                (["push"] + chatWays).map {
                    .setNotices(way: $0, kinds: one.kinds)
                })
        }
        .accessibilityIdentifier("level-\(one.rawValue)")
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
        way == "push" ? pages.notices_browser : channelName(way)
    }
}

/// The exception being changed, or one being added.
private struct Excepted: Identifiable {
    var choice: NoticeChoice?
    let id = UUID()
}

private struct ExceptionsRow: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let graph: Graph
    @State var listing = false

    var body: some View {
        FromServer(
            graph: graph, answers: [NoticeChoice].self, command: .noticeChoices(), field: "noticeChoices"
        ) { choices, change in
            let own = choices.filter { choice in graph.team.bots.contains { $0.id == choice.agentId } }
            let name = pages.settingsPage_groups["excecoes"] ?? ""
            SettingsRow(title: name, note: words.app_exceptionsCount(own.count)) { listing = true }
                .accessibilityIdentifier("changeExceptions")
                .sheet(isPresented: $listing) {
                    ExceptionsSheet(graph: graph, choices: own, change: change)
                }
        }
    }
}

private struct ExceptionsSheet: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    @Environment(\.dismiss) var dismiss
    let graph: Graph
    /// Only those of bots that are still there.
    let choices: [NoticeChoice]
    let change: @MainActor ([Command]) -> Void
    @State var open: Excepted?

    var body: some View {
        let others = graph.team.bots.filter { bot in !choices.contains { $0.agentId == bot.id } }
        SheetBox(title: pages.settingsPage_groups["excecoes"] ?? "") {
            ForEach(choices, id: \.agentId) { choice in
                let bot = graph.team.agent(choice.agentId)
                HStack(spacing: 10) {
                    Faced(bot: bot, size: 32) {
                        Text(bot.name).letters(Letters.s15, .semibold)
                        Note(pages.inside_aboutNames[choice.about] ?? "")
                    }
                    PillButton(text: pages.settingsPage_change, height: 44) { open = Excepted(choice: choice) }
                        .accessibilityLabel("\(pages.settingsPage_change): \(bot.name)")
                }
            }
            if !others.isEmpty {
                PillButton(text: pages.notices_exceptions_add, wide: true) { open = Excepted() }
                    .accessibilityIdentifier("addException")
            }
            PillButton(text: words.close, fill: .quiet, wide: true) { dismiss() }
        }
        .sheet(item: $open) { one in
            ExceptionSheet(others: others, choice: one.choice) { change([$0]) }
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
private struct QuietRow: View {
    @Environment(\.pages) var pages
    let graph: Graph
    var toggle = true
    @State var changing = false

    var body: some View {
        FromServer(graph: graph, answers: Quiet.self, command: .quiet(), field: "quiet", nothing: night(days: [])) {
            quiet, change in
            let on = !quiet.days.isEmpty
            DetailRow(
                title: pages.offering_quiet,
                detail: on ? pages.offering_quietDetail(quiet.from, quiet.to) : pages.offering_quietOff
            ) {
                if toggle {
                    Knob(label: pages.offering_quiet, on: on) { turned in
                        var set = turned ? night() : quiet
                        if !turned { set.days = [] }
                        change([.quiet(set: set)])
                    }
                } else {
                    PillButton(text: pages.settingsPage_change, height: 44) { changing = true }
                        .accessibilityLabel("\(pages.settingsPage_change): \(pages.offering_quiet)")
                }
            }
            .opening(toggle ? { changing = true } : nil)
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
private struct SoundRow: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let graph: Graph
    @State var player: AVAudioPlayer?
    @State var failed = ""
    @State var choosing = false

    private var chosen: String { graph.team.way.chime?.rawValue ?? "off" }

    var body: some View {
        let name = pages.settingsPage_groups["som"] ?? ""
        SettingsRow(title: name, note: pages.notices_chimes[chosen] ?? "") { choosing = true }
            .accessibilityIdentifier("changeSound")
            .disabled(graph.team.link != .online)
            .sheet(isPresented: $choosing) {
                SheetBox(title: name) {
                    Note(pages.notices_chimeHelp)
                    ForEach(["off", "bell", "drop", "ring"], id: \.self) { one in
                        OptionRow(text: pages.notices_chimes[one] ?? one, on: one == chosen) {
                            choose(Chime(rawValue: one))
                        }
                        .accessibilityIdentifier("chime-\(one)")
                    }
                    Failure(text: failed)
                    PillButton(text: words.close, fill: .quiet, wide: true) { choosing = false }
                }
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
        Card { QuietRow(graph: graph, toggle: false) }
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
                chosen: offering.reach, even: true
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
        Card {
            Title(pages.settingsPage_groups["temas"] ?? "", size: Letters.s16)
            ForEach(topicLooks, id: \.key) { topic in
                if topic.key != topicLooks[0].key { Divider() }
                HStack(spacing: 12) {
                    Icon(art: topic.art, ink: tone(topic.tone), size: 28, lit: true)
                    SwitchLine(
                        label: pages.offering_topics_name[topic.key] ?? "",
                        on: Binding(
                            get: { offering.topics?.contains(topic.key) == true },
                            set: { on in
                                var one = offering
                                let others = (offering.topics ?? []).filter { $0 != topic.key }
                                one.topics = on ? others + [topic.key] : others
                                set(one)
                            }), help: pages.offering_topics_example[topic.key] ?? "")
                }
            }
        }
    }

    private var topicLooks: [(key: String, art: Art, tone: String)] {
        [
            ("deadlines", Icons.calendarClock, "orange"), ("replies", Icons.messages, "green"),
            ("next", Icons.listChecks, "blue"), ("ideas", Icons.sparkle, "violet"),
        ]
    }
}
