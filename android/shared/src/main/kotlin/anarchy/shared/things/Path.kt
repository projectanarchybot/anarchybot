// A flow as a path: its steps and the ways between them. A way only leads to a later step, by
// position, so everything here reads the steps once, from the first (web/src/flows/path.ts).
package anarchy.shared.things

import anarchy.shared.contract.FlowRun
import anarchy.shared.contract.PathStep
import anarchy.shared.contract.Way

/** The most steps a flow has, and ways out of a step. */
const val MOST_STEPS = 12
const val MOST_WAYS = 3

/** Where a step leads when nothing is said: to the one after it. */
private fun nextInLine(
    position: Int,
    count: Int,
): List<Way> = if (position + 1 < count) listOf(Way(position + 1)) else emptyList()

private val PathStep.out: List<Way> get() = ways.orEmpty()

/** With every way written out, as it is changed on screen. */
fun spelled(steps: List<PathStep>): List<PathStep> =
    steps.mapIndexed { at, step -> step.copy(ways = step.ways ?: nextInLine(at, steps.size)) }

/** As it is sent: a plain line says nothing of its ways, and one way alone says no "if". */
fun written(steps: List<PathStep>): List<PathStep> =
    steps.mapIndexed { at, step ->
        val kept = if (step.out.size > 1) step.out else step.out.map { Way(it.to) }
        step.copy(ways = kept.takeIf { it != nextInLine(at, steps.size) })
    }

/** Every way that leads at or past `from` moves by `by`. */
private fun shifted(
    ways: List<Way>,
    from: Int,
    by: Int,
): List<Way> = ways.map { if (it.to >= from) it.copy(to = it.to + by) else it }

/** Makes room at `position`, with every way still leading where it did. */
private fun opened(
    steps: List<PathStep>,
    position: Int,
): MutableList<PathStep> = steps.map { it.copy(ways = shifted(it.out, position, 1)) }.toMutableList()

/** Puts a step between `after` and wherever it led. */
fun addStep(
    steps: List<PathStep>,
    after: Int,
    step: PathStep,
): List<PathStep> {
    val position = after + 1
    val next = opened(steps, position)
    val before = next[after]
    next[after] = before.copy(ways = listOf(Way(position)))
    next.add(position, step.copy(ways = before.out))
    return next
}

/** One way more out of `from`, to a new step that goes on where the first of them does. */
fun addWay(
    steps: List<PathStep>,
    from: Int,
    step: PathStep,
): List<PathStep> {
    val ways = steps[from].out
    if (ways.isEmpty()) return addStep(steps, from, step)
    val position = ways.maxOf { it.to } + 1
    val next = opened(steps, position)
    val onward = next[ways.first().to].out.filter { it.to > position }
    next[from] = next[from].copy(ways = next[from].out + Way(position))
    next.add(position, step.copy(ways = onward))
    return next
}

/** Takes a step out: whoever led to it leads where it did. */
fun removeStep(
    steps: List<PathStep>,
    gone: Int,
): List<PathStep> {
    val onward = steps[gone].out

    fun around(ways: List<Way>): List<Way> {
        val led =
            ways.flatMap { way ->
                when {
                    way.to != gone -> listOf(way)
                    onward.size == 1 -> listOf(way.copy(to = onward.first().to))
                    ways.size == 1 -> onward
                    else -> emptyList()
                }
            }
        return shifted(led.distinctBy { it.to }.take(MOST_WAYS), gone + 1, -1)
    }
    return steps.filterIndexed { at, _ -> at != gone }.map { it.copy(ways = around(it.out)) }
}

/** Changes what two steps do, leaving the ways where they are. */
fun swapSteps(
    steps: List<PathStep>,
    a: Int,
    b: Int,
): List<PathStep> =
    steps.mapIndexed { at, step ->
        when (at) {
            a -> steps[b].copy(ways = step.ways)
            b -> steps[a].copy(ways = step.ways)
            else -> step
        }
    }

/** Takes a way out, with the steps that only it led to. */
fun removeWay(
    steps: List<PathStep>,
    from: Int,
    at: Int,
): List<PathStep> {
    var next =
        steps.mapIndexed { position, step ->
            if (position ==
                from
            ) {
                step.copy(ways = step.out.filterIndexed { i, _ -> i != at })
            } else {
                step
            }
        }
    while (true) {
        val reached = next.flatMap { step -> step.out.map { it.to } }.toSet() + 0
        val lost = next.indices.firstOrNull { it !in reached } ?: return next
        next = removeStep(next, lost)
    }
}

/** The column the run is at, and how many there are, both counted from 1. A column is how far a step
 * is from the start by the longest way there. */
fun progressOf(run: FlowRun): Pair<Int, Int> {
    val columns = IntArray(run.steps.size)
    run.steps.forEachIndexed { at, step ->
        step.ways.filter { it.to < columns.size }.forEach { columns[it.to] = maxOf(columns[it.to], columns[at] + 1) }
    }
    return (columns.getOrElse(run.step) { 0 } + 1) to ((columns.maxOrNull() ?: 0) + 1)
}
