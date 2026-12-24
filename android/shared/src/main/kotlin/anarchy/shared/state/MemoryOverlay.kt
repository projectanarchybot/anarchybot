// What is known of the person with the answers that still wait to be sent already in it.
package anarchy.shared.state

import anarchy.shared.contract.Fact
import anarchy.shared.contract.Finding
import anarchy.shared.contract.Proposal

/** `archived` says which of the two lists this is: forgetting takes from one, bringing back from the other. */
fun List<Fact>.after(
    writes: List<Write>,
    archived: Boolean,
): List<Fact> =
    writes.fold(this) { facts, write ->
        val command = write.command
        val id = command.fields.words("id")

        fun changed(change: (Fact) -> Fact) = facts.map { if (it.id == id) change(it) else it }

        when (command.type) {
            "removeMemoryNote" -> if (archived) facts else facts.filterNot { it.id == id }
            "restoreFact" -> if (archived) facts.filterNot { it.id == id } else facts
            "confirmFact" -> changed { it.copy(confirmed = true) }
            "pinFact" -> changed { it.copy(pinned = command.fields.yes("pinned")) }
            "correctFact" ->
                changed { it.copy(text = command.fields.words("text") ?: it.text, subject = command.fields.words("subject") ?: it.subject) }
            else -> facts
        }
    }

fun List<Proposal>.answered(writes: List<Write>): List<Proposal> {
    val gone = writes.filter { it.command.type == "answerProposal" }.mapNotNull { it.command.fields.words("id") }.toSet()
    val imports = writes.any { it.command.type == "answerImports" }
    return filterNot { it.id in gone || (imports && it.origin == "imported") }
}

fun List<Finding>.decided(writes: List<Write>): List<Finding> {
    val gone = writes.filter { it.command.type == "answerFinding" }.mapNotNull { it.command.fields.words("id") }.toSet()
    return filterNot { it.id in gone }
}
