// What is offered ready once an account is linked, as web/src/linking/LinkedOffers.svelte. Each is made as
// the example of its app is, and none chooses a bot: the person does.

private let everyDay = Array(1...7)
private let workdays = Array(1...5)
private let sunday = [7]

public struct LinkedOffer: Sendable {
    /// Of the face on its line, which is of no bot of the team.
    public var color: String
    public var name: String
    public var moment: String
    /// What saves it, for the id it gets, the bot and the zone of the device.
    public var command: @Sendable (_ id: String, _ agentId: String, _ zone: String) -> Command
}

public func linkedOffers(mail: Bool, _ words: any Words, _ pages: any PageWords) -> [LinkedOffer] {
    func routine(_ color: String, _ said: (name: String, task: String), _ days: [Int], _ hour: String) -> LinkedOffer {
        let moment = When(kind: "clock", days: days, at: hour)
        let brief = briefWhen(words, pages, moment)
        return LinkedOffer(color: color, name: said.name, moment: brief) { id, agentId, zone in
            var made = newRoutine(id, zone: zone)
            made.name = said.name
            made.task = said.task
            made.when = moment
            made.agentId = agentId
            return .putRoutine(planOf(made))
        }
    }

    func automation(
        _ color: String, event: String, name: String, moment: String, task: String, condition: String = "",
        filters: [String: String] = [:]
    ) -> LinkedOffer {
        LinkedOffer(color: color, name: name, moment: moment) { id, agentId, _ in
            var made = Automation(id: id, event: event, steps: [PathStep(agentId: agentId, task: task)])
            made.name = name
            made.ask = "outside"
            made.on = true
            made.filters = filters
            if !condition.isEmpty { made.onlyIf = Condition(kind: "sentence", text: condition) }
            return .putAutomation(plan(of: made))
        }
    }

    guard mail else {
        return [
            routine("violet", exampleWords(pages, "morning"), everyDay, "07:00"),
            routine("orange", (pages.linking_offers_week_name, pages.linking_offers_week_task), sunday, "18:00"),
            automation(
                "blue", event: "event_soon", name: pages.linking_offers_before_name,
                moment: pages.linking_offers_before_when, task: pages.linking_offers_before_task,
                filters: ["before": "60"]),
        ]
    }
    return [
        routine("green", exampleWords(pages, "mail"), workdays, "08:40"),
        automation(
            "blue", event: "mail_arrived", name: pages.linking_offers_bills_name,
            moment: pages.linking_offers_bills_when, task: pages.linking_offers_bills_task,
            condition: pages.linking_offers_bills_condition),
        automation(
            "orange", event: "mail_arrived", name: pages.linking_offers_invites_name,
            moment: pages.linking_offers_invites_when, task: pages.linking_offers_invites_task,
            condition: pages.linking_offers_invites_condition),
    ]
}
