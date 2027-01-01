// The store, as web/src/shop shows it on a phone: a search over all of it, the kinds of what it has and the
// front, with what is already linked first.
import AnarchyShared
import SwiftUI

private let skillsFirst = 5
private let inRow = 4
private let frontLines = 3
private let kinds = ["all", "bots", "services", "skills", "routines"]

/// Whether what is searched is in the name or in what is said of it.
private func says(_ name: String, _ detail: String, _ wanted: String) -> Bool {
    plain("\(name) \(detail)").contains(wanted)
}

/// What the store has to hand each time it is drawn.
private struct Stock {
    let team: TeamState
    let data: ShopData
    let tongue: String
    let pages: any PageWords
    let settings: StoreSettings?
    let services: [ListedService]
    let connectors: [Connector]
    let visible: [ListedService]
    let own: [Connector]
    let ready: [ReadyBot]
    let skills: [SkillLine]

    init(_ team: TeamState, _ data: ShopData, _ tongue: String, _ pages: any PageWords) {
        self.team = team
        self.data = data
        self.tongue = tongue
        self.pages = pages
        settings = team.storeSettings
        services = data.table.services.withList(settings?.store)
        connectors = settings?.connectors ?? []
        visible = services.offeredTo(settings, advanced: team.advanced, owns: team.owns)
        own = ownOf(services, connectors)
        ready = (team.answer(Questions.readyBots) ?? []).filter { $0.shelf != nil }
        skills = team.answer(Questions.skills)?.skills ?? []
    }

    func standing(_ service: ListedService) -> ServiceStanding { standingIn(service, services, settings) }

    func about(_ service: ListedService) -> String { service.said(in: tongue, data.said).first ?? "" }

    /// Linked here: what was added by hand is listed with the others added by hand, only once.
    var linked: [ListedService] {
        visible.filter { service in
            linkOf(service, connectors).map { !own.contains($0) } ?? (standing(service) != .off)
        }
    }

    var brazil: [ListedService] { visible.filter { tongue == "pt" && $0.brazil } }

    func matches(_ service: ListedService, _ wanted: String) -> Bool {
        let parts = services.parts(of: service).map(\.name)
        let words = service.said(in: tongue, data.said).prefix(2)
        let subject = pages.shop_subjects[service.subject] ?? ""
        return plain(([service.name] + parts + words + [subject]).joined(separator: " ")).contains(wanted)
    }

    /// Those the house made or the bots learned: what came from the store is shown with it.
    var here: [SkillLine] {
        skills.filter { skill in !data.said.skills.contains { plain($0.name) == plain(skill.name) } }
    }

    func kept(_ skill: ShopSkill) -> Bool { skills.contains { plain($0.name) == plain(skill.name) } }

    /// Whether the person has a bot of that job already.
    func owned(_ bot: ReadyBot) -> Bool {
        let jobs = [pages.ready_cards_title[bot.key], pages.laterBots_bots_job[bot.key]].compactMap { $0 }.map(plain)
        return team.bots.contains { jobs.contains(plain($0.role)) }
    }
}

struct ShopScreen: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let graph: Graph
    let way: Way
    @State var data: ShopData?
    @State private var kind = "all"
    @State private var subject = "all"
    @State private var every = false
    @State private var query = ""
    @State private var putting: ReadyBot?
    @State private var adding: ShopSkill?

    var body: some View {
        VStack(spacing: 0) {
            Header(title: words.apps["prontos"] ?? "")
            Listing(graph: graph) {
                if let data {
                    content(Stock(graph.team, data, graph.choices.language, pages))
                } else {
                    Text(pages.settingsPage_loading).letters().foregroundStyle(Tint.muted)
                }
            }
        }
        .followingStore(graph, $data)
        .task(id: graph.team.workspace?.skillsRev) { graph.tell { $0.read(Questions.skills) } }
        .task(id: graph.team.link == .online) { graph.tell { $0.read(Questions.readyBots) } }
        .sheet(item: $putting) { StoreBot(graph: graph, way: way, bot: $0) }
        .sheet(item: $adding) { LearnSkill(graph: graph, skill: $0) }
    }

    @ViewBuilder
    private func content(_ stock: Stock) -> some View {
        PillField(hint: pages.shop_search, text: $query, leading: Icons.search)
            .accessibilityIdentifier("shopSearch")
        Chips(name: pages.shop_kindsLabel, options: kinds.map { ($0, pages.shop_kinds[$0] ?? "") }, chosen: kind) {
            kind = $0
            subject = "all"
        }
        let wanted = plain(query.trimmingCharacters(in: .whitespacesAndNewlines))
        if !wanted.isEmpty {
            results(stock, wanted)
        } else {
            switch kind {
            case "services": services(stock)
            case "bots": ForEach(stock.ready) { bot($0, stock) }
            case "skills": skills(stock)
            case "routines": ReadyPlans(way: way)
            default: front(stock)
            }
        }
    }

    private func go(_ kind: String, _ subject: String = "all") {
        self.kind = kind
        self.subject = subject
    }

    private func open(_ service: ListedService) {
        graph.linking.open(service.key)
    }

    @ViewBuilder
    private func front(_ stock: Stock) -> some View {
        if let first = highlightOf(stock.ready, Date()) {
            Highlight(bot: first, owned: stock.owned(first), participates: !stock.team.watches) { putting = first }
        }
        linkedCard(stock)
        if !stock.brazil.isEmpty {
            ShopHead(title: pages.shop_brazil) { go("services") }
            row(Array(stock.brazil.prefix(inRow)))
        }
        ShopHead(title: pages.shop_kinds["services"] ?? "") { go("services") }
        let shown = stock.data.table.front.compactMap { key in stock.visible.first { $0.key == key } }
        ForEach(Array(stride(from: 0, to: shown.count, by: inRow)), id: \.self) { at in
            row(Array(shown[at..<min(at + inRow, shown.count)]))
        }
        if !stock.ready.isEmpty {
            ShopHead(title: pages.shop_kinds["bots"] ?? "") { go("bots") }
            ForEach(stock.ready.prefix(frontLines)) { bot($0, stock) }
        }
    }

    private func linkedCard(_ stock: Stock) -> some View {
        let linked = stock.linked
        let total = linked.count + stock.own.count
        let all = { go("services", "linked") }
        return Card(spacing: 0) {
            ShopHead(title: pages.shop_linked, all: total == 0 ? nil : all)
            if total == 0 { Note(pages.shop_nothingLinked) }
            ForEach(linked.prefix(frontLines)) { service in
                FrontLine(name: service.name, action: { open(service) }) {
                    ServiceMark(service: service, size: 32)
                } end: {
                    if stock.standing(service) == .linked {
                        Tag(pages.shop_isLinked, ink: Tint.greenInk, art: Icons.check)
                    } else {
                        Tag(pages.shop_enter)
                    }
                }
            }
            ForEach(stock.own.prefix(max(0, frontLines - linked.count))) { connector in
                FrontLine(name: connector.name, action: all) {
                    ConnectorMark(graph: graph, connector: connector, size: 32)
                } end: {
                    if connector.on != false && connector.error == nil {
                        Tag(pages.shop_isLinked, ink: Tint.greenInk, art: Icons.check)
                    } else {
                        Note(pages.shop_off)
                    }
                }
            }
        }
    }

    /// Up to four marks side by side, each with its name under it.
    private func row(_ services: [ListedService]) -> some View {
        HStack(alignment: .top, spacing: 8) {
            ForEach(services) { service in
                Button {
                    open(service)
                } label: {
                    VStack(spacing: 8) {
                        ServiceMark(service: service, size: 58)
                        Text(service.name).letters(Letters.s12, .medium).multilineTextAlignment(.center).lineLimit(2)
                    }
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 6)
                    .contentShape(RoundedRectangle(cornerRadius: 16))
                }
                .buttonStyle(.plain)
                .accessibilityIdentifier("service:\(service.key)")
            }
            ForEach(services.count..<inRow, id: \.self) { _ in Color.clear.frame(maxWidth: .infinity, maxHeight: 1) }
        }
    }

    /// What the services may be narrowed to.
    private func narrowed(_ stock: Stock, _ subjects: [String]) -> [(value: String, text: String)] {
        var chips: [(value: String, text: String)] = [("all", pages.shop_all), ("linked", pages.shop_linked)]
        if !stock.brazil.isEmpty { chips.append(("brazil", pages.shop_brazil)) }
        return chips + subjects.map { (value: $0, text: pages.shop_subjects[$0] ?? "") }
    }

    @ViewBuilder
    private func services(_ stock: Stock) -> some View {
        let subjects = stock.data.table.subjects.filter { one in stock.visible.contains { $0.subject == one } }
        Chips(name: pages.shop_chips, options: narrowed(stock, subjects), chosen: subject) { subject = $0 }
        switch subject {
        case "linked": lines(stock, pages.shop_linked, stock.linked)
        case "brazil": lines(stock, pages.shop_brazil, stock.brazil)
        default:
            ForEach(subjects.filter { subject == "all" || subject == $0 }, id: \.self) { one in
                let list = stock.visible.filter { $0.subject == one && !$0.middle }
                lines(stock, pages.shop_subjects[one] ?? "", list)
            }
            // What passes through another company comes last, apart from the rest.
            if subject == "all" || subject == "work" { lines(stock, pages.shop_middle, stock.visible.filter(\.middle)) }
        }
        if subject == "linked" && stock.linked.isEmpty && stock.own.isEmpty {
            Text(pages.shop_nothingLinked).letters().foregroundStyle(Tint.muted)
        }
        if subject == "all" || subject == "linked" { ownLines(stock) }
    }

    @ViewBuilder
    private func lines(_ stock: Stock, _ title: String, _ list: [ListedService]) -> some View {
        if !list.isEmpty {
            ShopHead(title: title)
            ForEach(list) { service in
                ServiceRow(service: service, about: stock.about(service), standing: stock.standing(service)) {
                    open(service)
                }
            }
        }
    }

    @ViewBuilder
    private func ownLines(_ stock: Stock) -> some View {
        if !stock.own.isEmpty {
            ShopHead(title: pages.shop_own)
            ForEach(stock.own) { connector in
                let said =
                    connector.error.flatMap { pages.connectors_errors[$0] }
                    ?? connector.tools.map(pages.connectors_tools) ?? (connector.on == false ? pages.shop_off : "")
                ShopLine(name: connector.name, about: said) {
                    ConnectorMark(graph: graph, connector: connector)
                } end: {
                    EmptyView()
                }
            }
        }
    }

    private func bot(_ bot: ReadyBot, _ stock: Stock) -> some View {
        let title = pages.ready_cards_title[bot.key] ?? ""
        let reach = bot.shelf
        return Card(spacing: 0) {
            HStack(spacing: 14) {
                BotFace(shape: reach?.shape ?? "", tone: tone(reach?.color ?? ""), size: 52, state: .resting)
                VStack(alignment: .leading, spacing: 2) {
                    Text(title).letters(Letters.s15, .semibold)
                    Note(pages.ready_cards_detail[bot.key] ?? "")
                    Text(mayOf(pages, bot)).letters(Letters.s12).foregroundStyle(Tint.muted)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                if stock.owned(bot) {
                    Tag(pages.ready_owned, ink: Tint.greenInk)
                } else if !stock.team.watches {
                    PillButton(text: pages.ready_put, height: 44) { putting = bot }
                        .accessibilityLabel(pages.ready_putNamed(title))
                        .accessibilityIdentifier("put:\(bot.key)")
                }
            }
        }
    }

    @ViewBuilder
    private func skills(_ stock: Stock) -> some View {
        ShopHead(title: pages.shop_here)
        if stock.here.isEmpty { Text(pages.shop_noSkills).letters().foregroundStyle(Tint.muted) }
        ForEach(stock.here) { here($0) }
        let ours = stock.data.said.skills
        let all = { every = true }
        ShopHead(title: pages.shop_fromStore, all: !every && ours.count > skillsFirst ? all : nil)
        ForEach(every ? ours : Array(ours.prefix(skillsFirst))) { stored($0, stock) }
    }

    private func here(_ skill: SkillLine) -> some View {
        let art = skillLooks.values.first { $0.mark == skill.icon }?.icon ?? Icons.sparkle
        return ShopLine(name: skill.name, about: skill.about) {
            Tile(art: art, tone: skill.color, size: 42)
        } end: {
            EmptyView()
        }
    }

    private func stored(_ skill: ShopSkill, _ stock: Stock) -> some View {
        ShopLine(name: skill.name, about: skill.about) {
            if let look = skillLooks[skill.key] { Tile(art: look.icon, tone: look.tone, size: 42) }
        } end: {
            if stock.kept(skill) {
                Tag(pages.ready_owned, ink: Tint.greenInk, art: Icons.check)
            } else if !stock.team.watches {
                PillButton(text: pages.ready_put, height: 44) { adding = skill }
                    .accessibilityLabel(pages.ready_putNamed(skill.name))
                    .accessibilityIdentifier("add:\(skill.key)")
            }
        }
    }

    @ViewBuilder
    private func results(_ stock: Stock, _ wanted: String) -> some View {
        let services = stock.visible.filter { stock.matches($0, wanted) }
        let bots = stock.ready.filter {
            says(pages.ready_cards_title[$0.key] ?? "", pages.ready_cards_detail[$0.key] ?? "", wanted)
        }
        let here = stock.here.filter { says($0.name, $0.about, wanted) }
        let stored = stock.data.said.skills.filter { says($0.name, $0.about, wanted) }
        let count = services.count + bots.count + here.count + stored.count
        Text(count == 0 ? pages.ready_none : pages.shop_results(count))
            .letters()
            .foregroundStyle(Tint.muted)
            .accessibilityAddTraits(.updatesFrequently)
        lines(stock, pages.shop_kinds["services"] ?? "", services)
        if !bots.isEmpty {
            ShopHead(title: pages.ready_bots)
            ForEach(bots) { bot($0, stock) }
        }
        if !here.isEmpty || !stored.isEmpty { ShopHead(title: pages.shop_kinds["skills"] ?? "") }
        ForEach(here) { self.here($0) }
        ForEach(stored) { self.stored($0, stock) }
    }
}

/// One of what is linked, on the front.
private struct FrontLine<Lead: View, End: View>: View {
    let name: String
    let action: () -> Void
    @ViewBuilder let lead: Lead
    @ViewBuilder let end: End

    var body: some View {
        Button(action: action) {
            HStack(spacing: 10) {
                lead
                Text(name).letters(Letters.s15, .medium).lineLimit(1).frame(maxWidth: .infinity, alignment: .leading)
                end
            }
            .frame(minHeight: 48)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }
}
