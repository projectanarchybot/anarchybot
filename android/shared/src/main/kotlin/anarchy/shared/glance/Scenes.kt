// What each widget shows, out of what is on the device: here which one, and those of the bots and
// their work. No bot is ever chosen for the person: with none chosen, a widget that needs one asks.
package anarchy.shared.glance

import anarchy.shared.contract.Agent
import anarchy.shared.contract.Item
import anarchy.shared.contract.Request
import anarchy.shared.generated.Icons
import anarchy.shared.generated.Words

internal const val HOME = "#/"
internal const val NEW_BOT = "#/novo-bot"
internal const val MOST_ROWS = 7

internal fun talkTo(
    bot: String,
    start: String = "",
) = Tap.Open("#/nova/$bot" + if (start.isEmpty()) "" else "/$start")

internal fun conversation(id: String) = Tap.Open("#/conversa/$id")

private const val MOST_BOTS = 5
private const val MOST_STAGES = 4
private const val MOST_CARDS = 3

/** Requests of a kind a yes from where one is can answer. The others are read or done in the app. */
val ANSWERED_FROM_OUTSIDE = setOf("read", "search", "edit", "command", "web", "tool", "ask", "press", "fill")

/** Of those, the ones that send something. */
private const val SENDS = "press"

private val STAGE_NAMES = listOf("todo", "doing", "waiting", "done")

fun sceneOf(
    widget: Glance,
    input: Input,
): Scene {
    val w = input.words
    val team = input.team ?: return Scene.Note("anarchy", w.app_enterNote, Tap.Open(HOME))
    val bots = team.bots
    if (widget.needsBot && team.workspace != null && bots.isEmpty()) {
        return Scene.Note(w.app_noBotsTitle, w.app_noBotsNote, Tap.Open(NEW_BOT))
    }
    val choice = input.chosen
    val bot = bots.find { it.id == choice?.bot }
    val all = choice?.bot == ALL_BOTS
    // Never chosen for them: it waits to be.
    val asks = widget.choose != Bots.None && bot == null && !(widget.choose == Bots.OneOrAll && all)
    if (asks || (widget.asks && choice == null)) {
        return Scene.Note(w.nameOf(widget), w.app_chooseNote, Tap.Choose)
    }
    return when (widget) {
        Glance.Ask -> ask(input, requireNotNull(bot))
        Glance.Bot -> one(input, requireNotNull(bot))
        Glance.Team -> team(input, bots)
        Glance.Waiting -> waiting(input, bot, requireNotNull(choice))
        Glance.Day -> day(input, requireNotNull(bot))
        Glance.Tasks -> tasks(input)
        Glance.Habit -> habit(input)
        Glance.Medicine -> medicine(input)
        Glance.Parcel -> parcel(input)
        Glance.Bill -> bill(input, requireNotNull(choice))
        Glance.Menu -> menu(input)
        Glance.Shopping -> shopping(input)
        Glance.Board -> board(input, bot, requireNotNull(choice))
        Glance.Progress -> progress(input, bot)
        Glance.Money -> money(input, requireNotNull(choice))
        Glance.Week -> week(input, requireNotNull(choice))
        Glance.Morning -> morning(input)
    }
}

/** The name of a widget, as the list of the system says it too. */
fun Words.nameOf(widget: Glance): String =
    when (widget) {
        Glance.Ask -> app_widgetName_ask
        Glance.Bot -> app_widgetName_bot
        Glance.Team -> app_widgetName_bots
        Glance.Waiting -> app_widgetName_waiting
        Glance.Day -> app_widgetName_day
        Glance.Tasks -> app_widgetName_tasks
        Glance.Habit -> app_widgetName_habit
        Glance.Medicine -> app_widgetName_medicine
        Glance.Parcel -> app_widgetName_parcel
        Glance.Bill -> app_widgetName_bill
        Glance.Menu -> app_widgetName_menu
        Glance.Shopping -> app_widgetName_shopping
        Glance.Board -> app_widgetName_board
        Glance.Progress -> app_widgetName_progress
        Glance.Money -> app_widgetName_money
        Glance.Week -> app_widgetName_week
        Glance.Morning -> app_widgetName_morning
    }

private fun ask(
    input: Input,
    bot: Agent,
): Scene {
    val w = input.words
    return Scene.Ask(
        Face(bot.shape, bot.color, "listening"),
        bot.name,
        w.ask,
        talkTo(bot.id),
        talkTo(bot.id, "falar"),
        listOf(
            Shortcut(w.app_photo, Icons.camera, "blue", talkTo(bot.id, "foto")),
            Shortcut(w.app_expense, Icons.receipt, "green", talkTo(bot.id, "gasto")),
            Shortcut(w.app_task, Icons.listChecks, "yellow", talkTo(bot.id, "tarefa")),
            Shortcut(w.call_phone, Icons.phone, "violet", Tap.Call(bot.id)),
        ),
    )
}

private fun latestOf(
    input: Input,
    bot: String,
): Tap {
    val latest =
        input.team
            ?.workspace
            ?.conversations
            ?.filter { bot in it.agentIds }
            ?.maxByOrNull { it.updatedAt }
    return latest?.let { conversation(it.id) } ?: talkTo(bot)
}

private fun one(
    input: Input,
    bot: Agent,
): Scene {
    val face = input.bot(bot.id)
    val live =
        input.team
            ?.workspace
            ?.live
            ?.find { it.activity.agentId == bot.id && it.activity.state == "working" }
    val title =
        input.team
            ?.workspace
            ?.conversations
            ?.find { it.id == live?.conversationId }
            ?.title
    val line = title?.takeIf { it.isNotEmpty() && input.chosen?.text != false } ?: input.words.botState[face.state].orEmpty()
    val tone =
        when (face.state) {
            "working", "thinking", "done" -> "greenInk"
            "waiting" -> "orangeInk"
            else -> "muted"
        }
    return Scene.One(face, bot.name, line, tone, latestOf(input, bot.id))
}

private fun team(
    input: Input,
    bots: List<Agent>,
): Scene {
    val waiting =
        input.team
            ?.workspace
            ?.requests
            .orEmpty()
            .size
    return Scene.Team(
        bots.take(MOST_BOTS).map { Named(input.bot(it.id), it.name, latestOf(input, it.id)) },
        if (waiting == 0) "" else input.words.app_waitingCount(waiting),
    )
}

private fun Input.requests(bot: Agent?): List<Request> =
    team
        ?.workspace
        ?.requests
        .orEmpty()
        .filter { bot == null || it.agentId == bot.id }
        .sortedBy { it.at }

private fun waiting(
    input: Input,
    bot: Agent?,
    choice: Choice,
): Scene {
    val w = input.words
    val request =
        input.requests(bot).firstOrNull()
            ?: return Scene.Note(w.app_nothingWaits, w.app_widgetAbout_waiting, Tap.Open(HOME), Icons.check, "green")
    val kind = request.approval.kind
    val name =
        input.team
            ?.agent(request.agentId)
            ?.name
            .orEmpty()
    val sends = kind == SENDS
    val title = if (sends) w.mayISend else w.wants(name, w.requestNames[kind] ?: kind)
    val line = if (choice.text) request.title.ifEmpty { request.approval.target } else w.app_unlockToRead
    val open = conversation(request.conversationId)
    val yes =
        if (input.asked(request.approval.id)) {
            Key(w.sendingAnswer, open, strong = true)
        } else {
            Key(
                if (sends) w.send else w.authorize,
                Tap.Do(Act(Deed.Yes, request.approval.id)),
                strong = true,
            )
        }
    val keys = listOfNotNull(Key(w.app_readIt, open), yes.takeIf { kind in ANSWERED_FROM_OUTSIDE && choice.text })
    return Scene.Said(input.bot(request.agentId), title, line, open, keys, waits = true)
}

/** The tasks of the board: those done count from Monday, as on the page. */
private fun Input.cards(bot: Agent?): List<Item> {
    val monday = mondayOf(today).atStartOfDay(zone).toInstant()
    return things("task").filter { task ->
        (bot == null || task.agentId == bot.id) && task.doneAt?.let { it >= monday.toEpochMilli() } != false
    }
}

private fun board(
    input: Input,
    bot: Agent?,
    choice: Choice,
): Scene {
    val w = input.words
    val tasks = input.cards(bot)

    fun stageOf(task: Item) = if (task.doneAt != null) "done" else task.stage ?: "todo"
    val counts =
        STAGE_NAMES.map { stage ->
            Count(tasks.count { stageOf(it) == stage }, w.board_short[stage].orEmpty(), stage == "waiting")
        }
    val cards =
        tasks
            .filter { stageOf(it) == "waiting" || stageOf(it) == "doing" }
            .sortedWith(compareBy<Item> { stageOf(it) != "waiting" }.thenBy { it.position.orEmpty() })
            .mapNotNull { task ->
                val who = task.agentId ?: return@mapNotNull null
                val waits = stageOf(task) == "waiting"
                val progress = task.progress?.let { w.app_ofTotal(it.done, it.total) }
                val line = progress.takeUnless { waits } ?: w.board_short[stageOf(task)].orEmpty()
                Card(
                    input.bot(who),
                    if (choice.text) task.title else w.app_unlockToRead,
                    line,
                    if (waits) "orangeInk" else "greenInk",
                    task.conversationId?.let(::conversation) ?: Tap.Open(HOME),
                )
            }.take(MOST_CARDS)
    return Scene.Board(w.app_widgetName_board, counts, cards, Tap.Open(HOME), input.since)
}

private fun progress(
    input: Input,
    bot: Agent?,
): Scene {
    val w = input.words
    val run =
        input.team
            ?.workspace
            ?.runs
            .orEmpty()
            .lastOrNull { run -> run.state == "running" && (bot == null || run.steps.any { it.agentId == bot.id }) }
            ?: return Scene.Note(w.app_noRuns, w.app_widgetAbout_progress, Tap.Open(HOME), Icons.check, "green")
    // The window that shows: the step it is at, and those around it.
    val first = (run.step - 1).coerceIn(0, (run.steps.size - MOST_STAGES).coerceAtLeast(0))
    val stages =
        run.steps.drop(first).take(MOST_STAGES).map { step ->
            val face = step.agentId?.let { Face(input.bot(it).shape, input.bot(it).color, stageState(step.state)) }
            Stage(face, step.title?.takeIf { it.isNotEmpty() } ?: step.task.substringBefore(' '))
        }
    return Scene.Progress(
        run.name,
        w.app_ofTotal((run.step + 1).coerceAtMost(run.steps.size), run.steps.size),
        stages,
        conversation(run.conversationId),
    )
}

private fun stageState(state: String) =
    when (state) {
        "done" -> "done"
        "doing" -> "working"
        "waiting" -> "waiting"
        else -> "resting"
    }
