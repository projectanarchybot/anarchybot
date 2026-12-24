// What a widget shows, with nothing of how it is drawn.
package anarchy.shared.glance

import anarchy.shared.generated.Art

/** Where a touch leads: a place of the app, as an address of the web, or a deed without opening it. */
sealed interface Tap {
    data class Open(
        val place: String,
    ) : Tap

    data class Do(
        val act: Act,
    ) : Tap

    /** A summary spoken by the server, only ever on a touch. */
    data class Hear(
        val piece: String,
    ) : Tap

    /** A call to a bot, which only the button of a widget of the app may ask for: no address does. */
    data class Call(
        val bot: String,
    ) : Tap

    /** The choices of the widget itself. */
    data object Choose : Tap
}

data class Face(
    val shape: String,
    val color: String,
    val state: String = "listening",
)

data class Named(
    val face: Face,
    val name: String,
    val open: Tap,
)

data class Key(
    val label: String,
    val tap: Tap,
    val strong: Boolean = false,
    val art: Art? = null,
)

/** A square of a shortcut. */
data class Shortcut(
    val label: String,
    val art: Art,
    val color: String,
    val tap: Tap,
)

data class Check(
    val title: String,
    val done: Boolean,
    val end: String = "",
    val tap: Tap? = null,
)

data class Moment(
    val time: String,
    val art: Art,
    val color: String,
    val title: String,
)

data class Card(
    val face: Face,
    val title: String,
    val line: String,
    val tone: String,
    val open: Tap,
)

data class Count(
    val number: Int,
    val label: String,
    val marked: Boolean,
)

/** A step of a flow: a bot's, or the person's when there is no face. */
data class Stage(
    val face: Face?,
    val label: String,
)

sealed interface Scene {
    /** `since` says how old what is shown is, when it is old. */
    val since: String? get() = null

    /** Only the mark or a drawing, and two lines: nothing to show, or something to do first. */
    data class Note(
        val title: String,
        val note: String,
        val tap: Tap,
        val art: Art? = null,
        val color: String = "ink",
    ) : Scene

    data class Ask(
        val face: Face,
        val name: String,
        val line: String,
        val open: Tap,
        /** The same conversation, already listening. */
        val talk: Tap,
        val shortcuts: List<Shortcut>,
    ) : Scene

    data class One(
        val face: Face,
        val name: String,
        val line: String,
        val tone: String,
        val open: Tap,
    ) : Scene

    data class Team(
        val bots: List<Named>,
        val waiting: String,
    ) : Scene

    /** A bot, what it says in two lines and the buttons under it: a request, or the morning. */
    data class Said(
        val face: Face,
        val title: String,
        val line: String,
        val open: Tap,
        val keys: List<Key>,
        /** A request stands out: its line and the edge of the card are orange. */
        val waits: Boolean = false,
        override val since: String? = null,
    ) : Scene

    data class Next(
        val art: Art,
        val time: String,
        val title: String,
        val place: String,
        val open: Tap,
    ) : Scene

    data class Day(
        val date: String,
        val title: String,
        val face: Face,
        val moments: List<Moment>,
        val tasks: List<Check>,
        val talk: Key,
        val next: Scene,
        override val since: String? = null,
    ) : Scene

    data class Tasks(
        val title: String,
        val count: String,
        val tasks: List<Check>,
        val open: Tap,
        override val since: String? = null,
    ) : Scene

    data class Habit(
        val done: Int,
        val of: Int,
        val count: String,
        val label: String,
        val plus: Tap?,
        val open: Tap,
        override val since: String? = null,
    ) : Scene

    data class Medicine(
        val title: String,
        val time: String,
        val take: Key?,
        val open: Tap,
        override val since: String? = null,
    ) : Scene

    data class Parcel(
        val headline: String,
        val line: String,
        val open: Tap,
        override val since: String? = null,
    ) : Scene

    data class Bill(
        val title: String,
        val due: String,
        val amount: String,
        val keys: List<Key>,
        val open: Tap,
        override val since: String? = null,
    ) : Scene

    data class Dinner(
        val label: String,
        val title: String,
        val missing: String,
        val add: Key?,
        val open: Tap,
        override val since: String? = null,
    ) : Scene

    data class Shopping(
        val title: String,
        val line: String,
        val count: String,
        val rows: List<Check>,
        val more: Key,
        val open: Tap,
        override val since: String? = null,
    ) : Scene

    data class Board(
        val title: String,
        val counts: List<Count>,
        val cards: List<Card>,
        val open: Tap,
        override val since: String? = null,
    ) : Scene

    data class Progress(
        val title: String,
        val count: String,
        val stages: List<Stage>,
        val open: Tap,
    ) : Scene

    data class Money(
        val title: String,
        val amount: String,
        val note: String,
        /** Over the ceiling: said by the words, and by their colour. */
        val over: Boolean,
        /** Nothing without a ceiling, and so no bar. */
        val part: Float?,
        val open: Tap,
        override val since: String? = null,
    ) : Scene

    data class Week(
        val title: String,
        val line: String,
        val numbers: List<Measure>,
        val open: Tap,
        override val since: String? = null,
    ) : Scene
}

/** A number of the week and how far it got. */
data class Measure(
    val label: String,
    val value: String,
    val part: Float,
    val color: String,
)
