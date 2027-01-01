// The ready routines, automations and flows of the store: each opens the form of its app already filled,
// which saves only when the person says.
import AnarchyShared
import SwiftUI

/// The ready automations as they are offered, on their page and in the store.
func automationChoices(_ pages: any PageWords) -> [Example] {
    pages.automations_examples_name.enumerated().map { at, name in
        Example(
            id: String(at), name: name,
            detail: pages.automations_sentence(pages.automations_aBot, pages.automations_examples_does[at]),
            color: automationExamples[at].color)
    }
}

/// The ready flows, likewise.
func flowChoices(_ pages: any PageWords) -> [Example] {
    flowExamples.indices.map { at in
        Example(
            id: String(at), name: sampleWords(pages, at).name,
            detail: pages.flows_steps(flowExamples[at].bots.count), color: flowExamples[at].color)
    }
}

struct ReadyPlans: View {
    @Environment(\.words) var words
    @Environment(\.pages) var pages
    let way: Way

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            ShopHead(title: pages.routinesPage_examplesTitle)
            Examples(
                examples: routineExamples.map {
                    Example(
                        id: $0.key, name: exampleWords(pages, $0.key).name,
                        detail: briefWhen(words, pages, $0.when), color: $0.color)
                }
            ) { way.go(.form("rotinas", "new:\($0)")) }
            ShopHead(title: pages.automations_examplesTitle)
            Examples(examples: automationChoices(pages)) { way.go(.form("automacoes", "new:\($0)")) }
            ShopHead(title: pages.flows_examplesTitle)
            Examples(examples: flowChoices(pages)) { way.go(.form("fluxos", "new:\($0)")) }
        }
    }
}
