// Each widget as the system draws it, with invented things: pictures light and dark, at its least
// and largest size and with the largest letters, to be looked at beside the approved drawings.
package anarchy.app

import anarchy.app.widgets.Drawn
import anarchy.app.widgets.Paint
import anarchy.shared.contract.Agenda
import anarchy.shared.contract.Agent
import anarchy.shared.contract.ConversationSummary
import anarchy.shared.contract.Item
import anarchy.shared.contract.Me
import anarchy.shared.contract.Piece
import anarchy.shared.contract.Routine
import anarchy.shared.contract.Run
import anarchy.shared.contract.WeekNumber
import anarchy.shared.contract.When
import anarchy.shared.contract.Workspace
import anarchy.shared.generated.PtWords
import anarchy.shared.glance.Choice
import anarchy.shared.glance.Fetched
import anarchy.shared.glance.Glance
import anarchy.shared.glance.Input
import anarchy.shared.glance.Spent
import anarchy.shared.glance.sceneOf
import anarchy.shared.state.TeamState
import android.content.Context
import android.content.res.Configuration
import android.graphics.Bitmap
import android.graphics.Canvas
import android.os.SystemClock
import android.util.Log
import android.view.View
import android.view.ViewGroup
import android.widget.FrameLayout
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import androidx.glance.appwidget.ExperimentalGlanceRemoteViewsApi
import androidx.glance.appwidget.GlanceRemoteViews
import androidx.test.platform.app.InstrumentationRegistry
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import java.io.File
import java.time.LocalDate
import java.time.YearMonth
import java.time.ZoneId

private const val SERVER = "https://casa.example"
private const val PERSON = "owner"
private const val LARGEST_LETTERS = 2f

private val SMALL = DpSize(170.dp, 170.dp)
private val MEDIUM = DpSize(364.dp, 170.dp)
private val LARGE = DpSize(364.dp, 382.dp)
private val LINE = DpSize(364.dp, 64.dp)

private fun sizesOf(widget: Glance) =
    when (widget) {
        Glance.Ask -> listOf(LINE, SMALL, MEDIUM)
        Glance.Bot, Glance.Habit, Glance.Medicine, Glance.Parcel, Glance.Money -> listOf(SMALL, MEDIUM)
        Glance.Day -> listOf(SMALL, LARGE)
        Glance.Shopping, Glance.Board -> listOf(MEDIUM, LARGE)
        else -> listOf(MEDIUM, LARGE)
    }

private fun item(
    kind: String,
    title: String,
    day: String? = LocalDate.now().toString(),
    data: Map<String, JsonElement> = emptyMap(),
) = Item(id = "$kind $title", kind = kind, title = title, day = day, data = JsonObject(data), version = 1)

private fun words(vararg of: String) = JsonArray(of.map(::JsonPrimitive))

private val NUMBERS =
    listOf(
        WeekNumber("Treinos", 2, 3),
        WeekNumber("Noites com 7 horas", 2, 6),
        WeekNumber("Gasto fora de casa", 12_000, 25_000, "BRL"),
    )

private val MORNING =
    Routine(
        "r",
        "Bom dia",
        "nina",
        on = true,
        `when` = When("clock", at = "07:00"),
        runs = listOf(Run(System.currentTimeMillis(), "done", conversationId = "c")),
    )

private val TEAM =
    TeamState(
        workspace =
            Workspace(
                me = Me(PERSON),
                conversations = listOf(ConversationSummary("c", latest = "Nina: 3 compromissos, 1 conta e chuva à tarde")),
                agents =
                    listOf(
                        Agent("lia", "Lia", shape = "petals", color = "violet"),
                        Agent("tobias", "Tobias", shape = "clover", color = "blue"),
                        Agent("dora", "Dora", shape = "arch", color = "pink"),
                        Agent("rui", "Rui", shape = "sun", color = "yellow"),
                        Agent("nina", "Nina", shape = "arch", color = "orange"),
                    ),
            ),
    )

private val THINGS =
    listOf(
        item("task", "Ligar para o banco"),
        item("task", "Separar documentos"),
        item("habit", "Copos", day = null, data = mapOf("per_week" to JsonPrimitive(8))),
        item("medicine", "Vitamina D", day = null, data = mapOf("times" to words("09:40"))),
        item("parcel", "Fone de ouvido", data = mapOf("last_state" to JsonPrimitive("saiu para entrega"))),
        item(
            "bill",
            "Conta de luz",
            data = mapOf("amount" to JsonObject(mapOf("cents" to JsonPrimitive(14890), "currency" to JsonPrimitive("BRL")))),
        ),
        item("meal", "Frango assado", data = mapOf("ingredients" to words("batata"))),
        item("entry", "Leite").copy(list = "Compras", doneAt = 1),
        item("entry", "Café").copy(list = "Compras"),
        item("appointment", "Dentista", data = mapOf("where" to JsonPrimitive("Rua das Flores"))),
    )

private fun input(
    team: TeamState?,
    bot: String,
) = Input(
    words = PtWords,
    team = team,
    choice = Choice(SERVER, PERSON, bot, money = true),
    server = SERVER,
    fetched =
        Fetched(
            SERVER,
            PERSON,
            THINGS.groupBy { it.kind },
            Agenda(THINGS),
            System.currentTimeMillis(),
            Spent("BRL", 124_000, 200_000, YearMonth.now().toString()),
            NUMBERS,
            listOf(MORNING),
            listOf(Piece("m1", "Bom dia", "nina")),
        ),
    pending = emptyList(),
    now = System.currentTimeMillis(),
    zone = ZoneId.systemDefault(),
)

private fun View.all(): Sequence<View> =
    sequence {
        yield(this@all)
        if (this@all is ViewGroup) for (at in 0 until childCount) yieldAll(getChildAt(at).all())
    }

/** Whatever can be touched says what it is. */
private fun named(view: View) {
    view.all().filter { it.hasOnClickListeners() }.forEach { touched ->
        assertTrue("something to touch without a name", touched.all().any { !it.contentDescription.isNullOrEmpty() })
    }
}

@OptIn(ExperimentalGlanceRemoteViewsApi::class)
private fun draw(
    context: Context,
    widget: Glance,
    input: Input,
    theme: String,
    size: DpSize,
): Bitmap {
    val paint = Paint(context, input.words, theme, 0, SERVER, PERSON)
    val scene = sceneOf(widget, input)
    val remote = runBlocking { GlanceRemoteViews().compose(context, size) { Drawn(paint, scene) }.remoteViews }
    lateinit var made: Bitmap
    InstrumentationRegistry.getInstrumentation().runOnMainSync {
        val view = remote.apply(context, FrameLayout(context))
        val width = paint.pixels(size.width.value.toInt())
        val height = paint.pixels(size.height.value.toInt())
        view.measure(
            View.MeasureSpec.makeMeasureSpec(width, View.MeasureSpec.EXACTLY),
            View.MeasureSpec.makeMeasureSpec(height, View.MeasureSpec.EXACTLY),
        )
        view.layout(0, 0, width, height)
        made = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888)
        view.draw(Canvas(made))
        // Inside the line around it, the card is of the card colour and not of the line's.
        assertEquals("the colour of the card", paint.palette.card.toArgb(), made.getPixel(paint.pixels(5), height / 2))
        named(view)
    }
    return made
}

fun picturesOfWidgets(
    context: Context,
    folder: File,
) {
    val large =
        context.createConfigurationContext(
            Configuration(context.resources.configuration).apply { fontScale = LARGEST_LETTERS },
        )

    fun keep(
        name: String,
        image: Bitmap,
    ) = File(folder, "$name.png").outputStream().use { image.compress(Bitmap.CompressFormat.PNG, 100, it) }

    for (widget in Glance.entries) {
        val name = "widget-${widget.name.lowercase()}"
        val input = input(TEAM, "nina")
        for (size in sizesOf(widget)) {
            for (theme in listOf("light", "dark")) {
                val start = SystemClock.elapsedRealtime()
                val image = draw(context, widget, input, theme, size)
                val took = SystemClock.elapsedRealtime() - start
                // Read in the log of the run, where the time to draw each one is reported.
                Log.i("widgets", "$name ${size.width.value.toInt()}x${size.height.value.toInt()} drawn in $took ms")
                keep("$name-${size.width.value.toInt()}x${size.height.value.toInt()}-$theme", image)
            }
        }
        keep("$name-largest-letters", draw(large, widget, input, "light", sizesOf(widget).first()))
        if (widget.needsBot) {
            val none = input(TeamState(workspace = Workspace(me = Me(PERSON))), "")
            keep("$name-no-bot", draw(context, widget, none, "light", sizesOf(widget).first()))
        }
    }
}
