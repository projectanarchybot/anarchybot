// What a form opened by a link brought, as a card (web/src/conversation/FormCard.svelte).
import AnarchyShared
import SwiftUI

/// For how long it is said to have arrived just now, in milliseconds.
private let recent: Int64 = 10 * 60_000
/// Past this an answer goes under its question.
private let short = 40

struct FormCard: View {
    @Environment(\.words) private var words
    @Environment(\.pages) private var pages
    let bot: Agent
    let form: ArrivedForm
    let at: Int64
    let running: Bool

    var body: some View {
        // Pictures are under the card, as files are.
        let rows = form.answers.filter { $0.kind != "picture" && $0.value != form.from }
        Card(radius: 24, spacing: 14) {
            HStack(spacing: 12) {
                BotFace(shape: bot.shape, tone: tone(bot.color), size: 44, state: running ? .working : nil)
                VStack(alignment: .leading, spacing: 0) {
                    Text(form.from.map { pages.flowForm_from(form.title, $0) } ?? form.title)
                        .letters(Letters.s16, .semibold)
                    Note(now() - at < recent ? pages.flowForm_arrivedNow : pages.flowForm_arrived)
                }
            }
            if !rows.isEmpty {
                VStack(alignment: .leading, spacing: 8) {
                    ForEach(rows.indices, id: \.self) { row(rows[$0]) }
                }
                .padding(14)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(Tint.field, in: RoundedRectangle(cornerRadius: 18))
            }
            Note(running ? "\(pages.flowForm_began(bot.name)) \(pages.flowForm_read)" : pages.flowForm_read)
        }
    }

    @ViewBuilder
    private func row(_ answer: FormAnswer) -> some View {
        let value = answer.kind == "day" ? pages.dayOfForm(answer.value, arrived: at, words) : answer.value
        if answer.value.count > short || answer.value.contains("\n") {
            VStack(alignment: .leading, spacing: 0) {
                Note(answer.label)
                Text(value).letters(Letters.s15, .medium)
            }
        } else {
            HStack(alignment: .firstTextBaseline, spacing: 12) {
                Note(answer.label).frame(maxWidth: .infinity, alignment: .leading)
                Text(value)
                    .letters(Letters.s15, .medium)
                    .multilineTextAlignment(.trailing)
                    .frame(maxWidth: .infinity, alignment: .trailing)
            }
        }
    }
}
