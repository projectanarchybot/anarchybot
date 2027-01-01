// Where the meeting of a group is marked: what is talked about, when, and who takes part. As
// web/src/meetings/PlanPage.svelte at the width of a phone.
import AnarchyShared
import SwiftUI

private let every = ["once", "week", "day"]
private let limits = [6, 10, 15, 20, 30, 40]
private let mostTopics = 20
private let mostMinutes = 120
private let usualMinutes = 3
private let usualHour = "09:00"

/// The topic whose box is open: a new one when it is past the last.
struct OpenedTopic: Identifiable {
    var id: Int
}

struct MeetingScreen: View {
    @Environment(\.words) var words
    @Environment(\.dismiss) var dismiss
    let graph: Graph
    let conversationId: String
    /// What the person changed, until the server says how it stands.
    @State var mine: MeetingEdit?
    @State var waiting = 0
    @State var heard = false
    @State var opened: OpenedTopic?
    @State var failure = ""

    private var conversation: Conversation? { graph.team.conversations[conversationId] }
    private var planned: Meeting? { conversation?.meetings.first { $0.state == "planned" } }
    private var going: Bool { conversation?.meetings.contains { $0.state == "going" } == true }

    /// The bots of the group, the one that conducts first.
    private var members: [Agent] {
        let team = graph.team
        let all = (conversation?.agentIds ?? []).map { team.agent($0) }.filter { !$0.removed }
        return all.filter { $0.id == planned?.chair } + all.filter { $0.id != planned?.chair }
    }

    var body: some View {
        let takesPart = !graph.team.watches
        VStack(spacing: 0) {
            Header(title: planned?.title ?? "") {
                if takesPart && planned != nil {
                    IconButton(
                        art: Icons.phone, label: words.meetings_begin, size: 44, drawn: 16, fill: Tint.strong,
                        ink: Tint.onStrong
                    ) { begin() }
                    .accessibilityIdentifier("begin")
                }
            }
            Failure(text: failure)
            if let problem = graph.callProblem, problem.conversationId == conversationId {
                CallFailure(text: problem.text)
            }
            if let planned {
                plan(planned, mine ?? planned.edit, takesPart: takesPart)
            } else {
                Spacer()
            }
        }
        .task { graph.tell { $0.open(conversationId) } }
        // The meeting is marked when the page is first opened. One that goes on is followed in the conversation.
        .task(id: [going, planned == nil]) {
            if going {
                dismiss()
            } else if planned == nil && takesPart, let session = graph.session {
                let reason = await session.refusal(.meetingPlan(conversationId, zone: TimeZone.current.identifier))
                failure = words.refused(reason)
            }
        }
        .onChange(of: planned?.edit) {
            heard = true
            if waiting == 0 { mine = nil }
        }
    }

    private func plan(_ planned: Meeting, _ edit: MeetingEdit, takesPart: Bool) -> some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 16) {
                agenda(planned, edit, takesPart: takesPart)
                times(edit, takesPart: takesPart)
                seats(planned, edit, takesPart: takesPart)
                Card(radius: 20) {
                    Title(words.meetings_after, size: Letters.s16)
                    SwitchLine(
                        label: words.meetings_toBoard,
                        on: Binding(get: { edit.toBoard }, set: { on in change(edit) { $0.toBoard = on } }),
                        help: words.meetings_onlyConfirmed
                    )
                    .disabled(!takesPart)
                }
            }
            .padding(16)
        }
        .scrollDismissesKeyboard(.interactively)
        .accessibilityIdentifier("plan")
        .sheet(item: $opened) { box in
            TopicSheet(
                topic: box.id < edit.topics.count ? edit.topics[box.id] : nil,
                bots: members.filter { edit.bots.contains($0.id) },
                save: { saved in
                    change(edit) {
                        if box.id < $0.topics.count { $0.topics[box.id] = saved } else { $0.topics.append(saved) }
                    }
                    opened = nil
                },
                remove: removal(edit, box.id),
                up: box.id > 0 && box.id < edit.topics.count ? { move(edit, box.id, to: box.id - 1) } : nil,
                down: box.id < edit.topics.count - 1 ? { move(edit, box.id, to: box.id + 1) } : nil)
        }
    }

    /// An agenda keeps at least one topic.
    private func removal(_ edit: MeetingEdit, _ at: Int) -> (() -> Void)? {
        guard at < edit.topics.count && edit.topics.count > 1 else { return nil }
        return {
            change(edit) { $0.topics.remove(at: at) }
            opened = nil
        }
    }

    private func move(_ edit: MeetingEdit, _ from: Int, to: Int) {
        change(edit) { $0.topics = $0.topics.moved(from, to: to) }
        opened = OpenedTopic(id: to)
    }

    private func change(_ edit: MeetingEdit, _ how: (inout MeetingEdit) -> Void) {
        guard let id = planned?.id, let session = graph.session else { return }
        var next = edit
        how(&next)
        mine = next
        waiting += 1
        heard = false
        failure = ""
        Task {
            let reason = await session.refusal(.meetingSave(id, next))
            waiting -= 1
            failure = words.refused(reason)
            if reason != nil || (waiting == 0 && heard) { mine = nil }
        }
    }

    /// By voice where calls can be made, in writing otherwise.
    private func begin() {
        guard let meeting = planned, let session = graph.session else { return }
        if graph.team.workspace?.calls == true {
            Task { await graph.ring(conversationId, meeting.chair, from: .new) }
        } else {
            Task {
                let reason = await session.refusal(.meetingStart(meeting.id))
                failure = words.refused(reason)
                // One in writing may be over before it is seen going on.
                if reason == nil { dismiss() }
            }
        }
    }

    private func agenda(_ planned: Meeting, _ edit: MeetingEdit, takesPart: Bool) -> some View {
        let chair = members.first { $0.id == planned.chair }
        let built = chair.map { words.meetings_built($0.name) } ?? ""
        return Card(radius: 20) {
            Title(words.meetings_agenda, size: Letters.s16)
            Note("\(built) \(words.meetings_cost(planned.requests))".trimmingCharacters(in: .whitespaces))
            VStack(spacing: 0) {
                ForEach(Array(edit.topics.enumerated()), id: \.offset) { at, topic in
                    line(topic, at: at, takesPart: takesPart)
                }
            }
            if takesPart && edit.topics.count < mostTopics {
                Button {
                    opened = OpenedTopic(id: edit.topics.count)
                } label: {
                    HStack(spacing: 10) {
                        Icon(art: Icons.plus, ink: Tint.muted, size: 18)
                        Text(words.meetings_addTopic).letters().foregroundStyle(Tint.muted)
                    }
                    .padding(.horizontal, 14)
                    .frame(maxWidth: .infinity, minHeight: 48, alignment: .leading)
                    .background(Tint.field, in: RoundedRectangle(cornerRadius: 14))
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityIdentifier("addTopic")
            }
        }
    }

    private func line(_ topic: TopicEdit, at: Int, takesPart: Bool) -> some View {
        HStack(spacing: 12) {
            // On a phone a line is moved by the buttons of its own box.
            IconButton(
                art: Icons.menu, label: words.meetings_reorder(topic.title), size: 44, drawn: 18, ink: Tint.outline
            ) { opened = OpenedTopic(id: at) }
            .disabled(!takesPart)
            Button {
                opened = OpenedTopic(id: at)
            } label: {
                HStack(spacing: 12) {
                    Text(String(at + 1)).letters(Letters.s15, .semibold).foregroundStyle(Tint.muted)
                    Text(topic.title)
                        .letters(Letters.s15, .medium)
                        .lineLimit(2)
                        .frame(maxWidth: .infinity, alignment: .leading)
                    if let owner = topic.agentId.map({ graph.team.agent($0) }) {
                        BotFace(shape: owner.shape, tone: tone(owner.color), size: 28)
                            .accessibilityElement()
                            .accessibilityLabel(owner.name)
                    }
                    Note(words.meetings_short(topic.minutes))
                }
                .frame(minHeight: 44)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .disabled(!takesPart)
            .accessibilityIdentifier("topic")
        }
        .frame(minHeight: 56)
    }

    /// How often, on what day, at what hour, and how much may be said.
    private func times(_ edit: MeetingEdit, takesPart: Bool) -> some View {
        Card(radius: 20) {
            Title(words.meetings_when, size: Letters.s16)
            Segmented(
                name: words.meetings_when,
                options: every.map { (value: $0, text: words.meetings_every[$0] ?? "") }, chosen: edit.every
            ) { way in
                change(edit) {
                    $0.every = way
                    if $0.at.isEmpty && way != "once" { $0.at = usualHour }
                }
            }
            if edit.every == "week" {
                Pick(name: words.meetings_weekday, options: days, chosen: String(edit.weekday)) { day in
                    change(edit) { $0.weekday = Int(day) ?? $0.weekday }
                }
            }
            DayField(
                label: words.meetings_hour,
                value: Binding(get: { edit.at }, set: { at in change(edit) { $0.at = at } }), hour: true)
            // What runs with nobody there has an end set by the person.
            if edit.every != "once" || !edit.at.isEmpty {
                let usual = [(value: "", text: words.meetings_usual)]
                Pick(
                    name: words.meetings_limit,
                    options: usual + limits.map { (value: String($0), text: words.meetings_speeches($0)) },
                    chosen: edit.turnLimit.map { String($0) } ?? ""
                ) { limit in
                    change(edit) { $0.turnLimit = Int(limit) }
                }
            }
        }
        .disabled(!takesPart)
    }

    /// The days of the week, Monday being 1.
    private var days: [(value: String, text: String)] {
        let formatter = DateFormatter()
        formatter.locale = Locale(identifier: words.language)
        let names = formatter.standaloneWeekdaySymbols ?? []
        guard names.count == 7 else { return [] }
        return (1...7).map { day in
            let name = names[day % 7]
            return (value: String(day), text: name.prefix(1).uppercased() + name.dropFirst())
        }
    }

    private func seats(_ planned: Meeting, _ edit: MeetingEdit, takesPart: Bool) -> some View {
        Card(radius: 20) {
            Title(words.meetings_who, size: Letters.s16)
            VStack(spacing: 6) {
                ForEach(members) { bot in
                    let sits = edit.bots.contains(bot.id)
                    let chairs = bot.id == planned.chair
                    let on = Binding(
                        get: { sits },
                        set: { on in
                            change(edit) {
                                if on { $0.bots.append(bot.id) } else { $0.bots.removeAll { $0 == bot.id } }
                            }
                        })
                    Toggle(isOn: on) {
                        Faced(bot: bot, size: 44) {
                            Text(name(bot, chairs: chairs)).letters(Letters.s15, .medium)
                            Note(about(bot, planned, sits: sits, chairs: chairs))
                        }
                    }
                    .tint(Tint.strong)
                    .disabled(!takesPart || chairs)
                }
            }
        }
    }

    private func name(_ bot: Agent, chairs: Bool) -> String {
        if chairs { return words.meetings_conducts(bot.name) }
        return bot.role.isEmpty ? bot.name : words.meetings_named(bot.name, bot.role.lowercased())
    }

    private func about(_ bot: Agent, _ planned: Meeting, sits: Bool, chairs: Bool) -> String {
        if !sits { return words.meetings_out }
        if chairs && planned.previous { return words.meetings_lastTime }
        return planned.bots.first { $0.agentId == bot.id }?.task ?? words.meetings_prepares
    }
}

/// One line of the agenda being changed, or a new one.
private struct TopicSheet: View {
    @Environment(\.words) var words
    @Environment(\.dismiss) var dismiss
    let topic: TopicEdit?
    let bots: [Agent]
    let save: (TopicEdit) -> Void
    let remove: (() -> Void)?
    let up: (() -> Void)?
    let down: (() -> Void)?
    @State var title = ""
    @State var agentId = ""
    @State var minutes = ""

    var body: some View {
        SheetBox {
            HStack {
                Title(words.meetings_topic, size: Letters.s18).frame(maxWidth: .infinity, alignment: .leading)
                IconButton(art: Icons.x, label: words.close, size: 44) { dismiss() }
            }
            FieldLabel(words.meetings_topicName)
            PillField(hint: words.meetings_topicName, text: $title).accessibilityIdentifier("topicName")
            Pick(
                name: words.meetings_whose,
                options: [(value: "", text: words.meetings_everyone)] + bots.map { (value: $0.id, text: $0.name) },
                chosen: agentId
            ) { agentId = $0 }
            FieldLabel(words.meetings_minutes)
            PillField(hint: words.meetings_minutes, text: $minutes, keyboard: .numberPad)
            if up != nil || down != nil {
                HStack(spacing: 8) {
                    if let up { PillButton(text: words.board_up, height: 44, action: up) }
                    if let down { PillButton(text: words.board_down, height: 44, action: down) }
                }
            }
            if let remove { PillButton(text: words.meetings_remove, fill: .quiet, height: 44, action: remove) }
            Submit(text: words.form_save, action: write)
                .accessibilityIdentifier("saveTopic")
        }
        .onAppear {
            title = topic?.title ?? ""
            agentId = topic?.agentId ?? ""
            minutes = String(topic?.minutes ?? usualMinutes)
        }
    }

    private func write() {
        let named = title.trimmingCharacters(in: .whitespacesAndNewlines)
        if named.isEmpty { return }
        let count = min(mostMinutes, max(1, Int(minutes.trimmingCharacters(in: .whitespaces)) ?? 1))
        save(TopicEdit(id: topic?.id, title: named, agentId: agentId.isEmpty ? nil : agentId, minutes: count))
    }
}
