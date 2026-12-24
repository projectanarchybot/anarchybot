// The widgets there are, and what each asks the person when it is put on the screen.
package anarchy.shared.glance

enum class Bots { None, One, OneOrAll }

enum class Glance(
    val choose: Bots = Bots.None,
    /** Without any bot it has nothing to say. */
    val needsBot: Boolean = false,
    val asksText: Boolean = false,
    val asksMoney: Boolean = false,
    /** The kinds of things it reads. */
    val reads: Set<String> = emptySet(),
    val readsAgenda: Boolean = false,
) {
    Ask(Bots.One, needsBot = true),
    Bot(Bots.One, needsBot = true),
    Team(needsBot = true),
    Waiting(Bots.OneOrAll, needsBot = true, asksText = true),
    Day(Bots.One, needsBot = true, reads = setOf("task"), readsAgenda = true),
    Tasks(reads = setOf("task")),
    Habit(reads = setOf("habit")),
    Medicine(reads = setOf("medicine")),
    Parcel(reads = setOf("parcel")),
    Bill(asksMoney = true, reads = setOf("bill")),
    Menu(reads = setOf("meal", "entry")),
    Shopping(reads = setOf("entry")),
    Board(Bots.OneOrAll, needsBot = true, asksText = true, reads = setOf("task")),
    Progress(Bots.OneOrAll, needsBot = true),
    Money(asksMoney = true),
    Week(needsBot = true, asksMoney = true),
    Morning(needsBot = true),
    ;

    /** Whether there is anything to ask when it is put on the screen. */
    val asks: Boolean get() = choose != Bots.None || asksText || asksMoney
}

/** "Todos", where a bot may be chosen. */
const val ALL_BOTS = "all"
