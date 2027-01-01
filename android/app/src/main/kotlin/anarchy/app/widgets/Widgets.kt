// The widgets there are for the system: one of each, the size being the only thing that changes it.
package anarchy.app.widgets

import anarchy.app.graph
import anarchy.shared.glance.Glance
import anarchy.shared.glance.Input
import anarchy.shared.glance.Scene
import anarchy.shared.glance.sceneOf
import android.appwidget.AppWidgetManager
import android.content.ComponentName
import android.content.Context
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.glance.GlanceId
import androidx.glance.LocalContext
import androidx.glance.appwidget.GlanceAppWidget
import androidx.glance.appwidget.GlanceAppWidgetManager
import androidx.glance.appwidget.GlanceAppWidgetReceiver
import androidx.glance.appwidget.SizeMode
import androidx.glance.appwidget.provideContent
import androidx.glance.appwidget.updateAll
import java.time.ZoneId

/** What a widget is drawn from, as it is on the device right now. */
fun inputOf(
    context: Context,
    appWidgetId: Int,
): Input {
    val graph = context.graph
    val session = graph.session
    return Input(
        words = graph.words(),
        team = session?.state?.value,
        choice = graph.shelf.choice(appWidgetId),
        server = session?.server?.key.orEmpty(),
        fetched = graph.shelf.fetched,
        pending = graph.shelf.pending,
        now = System.currentTimeMillis(),
        zone = ZoneId.systemDefault(),
    )
}

/** A scene, as its drawing. */
@Composable
fun Drawn(
    paint: Paint,
    scene: Scene,
) = when (scene) {
    is Scene.Note -> Note(paint, scene)
    is Scene.Ask -> Ask(paint, scene)
    is Scene.One -> One(paint, scene)
    is Scene.Team -> Team(paint, scene)
    is Scene.Said -> Said(paint, scene)
    is Scene.Next -> Next(paint, scene)
    is Scene.Day -> Day(paint, scene)
    is Scene.Tasks -> Tasks(paint, scene)
    is Scene.Habit -> Habit(paint, scene)
    is Scene.Medicine -> Medicine(paint, scene)
    is Scene.Parcel -> Parcel(paint, scene)
    is Scene.Bill -> Bill(paint, scene)
    is Scene.Dinner -> Dinner(paint, scene)
    is Scene.Shopping -> Shopping(paint, scene)
    is Scene.Board -> Board(paint, scene)
    is Scene.Progress -> Progress(paint, scene)
    is Scene.Money -> Spending(paint, scene)
    is Scene.Week -> Week(paint, scene)
}

@Composable
fun WidgetContent(
    widget: Glance,
    appWidgetId: Int,
) {
    val context = LocalContext.current
    val graph = context.graph
    val changes by graph.shelf.changes.collectAsState()
    key(changes) {
        val input = inputOf(context, appWidgetId)
        val paint =
            Paint(context, input.words, graph.choices.theme, appWidgetId, input.server, input.team?.me.orEmpty())
        Drawn(paint, sceneOf(widget, input))
    }
}

abstract class Widget(
    private val widget: Glance,
) : GlanceAppWidget() {
    override val sizeMode = SizeMode.Exact

    override suspend fun provideGlance(
        context: Context,
        id: GlanceId,
    ) {
        val appWidgetId = GlanceAppWidgetManager(context).getAppWidgetId(id)
        provideContent { WidgetContent(widget, appWidgetId) }
    }

    override suspend fun onDelete(
        context: Context,
        glanceId: GlanceId,
    ) = context.graph.shelf.drop(GlanceAppWidgetManager(context).getAppWidgetId(glanceId))
}

abstract class Receiver(
    private val widget: Widget,
) : GlanceAppWidgetReceiver() {
    override val glanceAppWidget: GlanceAppWidget get() = widget

    /** The first of its kind was placed, or the device started again. */
    override fun onEnabled(context: Context) {
        super.onEnabled(context)
        Looks.schedule(context)
    }

    override fun onDisabled(context: Context) {
        super.onDisabled(context)
        if (placed(context).isEmpty()) Looks.end(context)
    }
}

class AskWidget : Widget(Glance.Ask)

class BotWidget : Widget(Glance.Bot)

class TeamWidget : Widget(Glance.Team)

class WaitingWidget : Widget(Glance.Waiting)

class DayWidget : Widget(Glance.Day)

class TasksWidget : Widget(Glance.Tasks)

class HabitWidget : Widget(Glance.Habit)

class MedicineWidget : Widget(Glance.Medicine)

class ParcelWidget : Widget(Glance.Parcel)

class BillWidget : Widget(Glance.Bill)

class MenuWidget : Widget(Glance.Menu)

class ShoppingWidget : Widget(Glance.Shopping)

class BoardWidget : Widget(Glance.Board)

class ProgressWidget : Widget(Glance.Progress)

class MoneyWidget : Widget(Glance.Money)

class WeekWidget : Widget(Glance.Week)

class MorningWidget : Widget(Glance.Morning)

class AskReceiver : Receiver(AskWidget())

class BotReceiver : Receiver(BotWidget())

class TeamReceiver : Receiver(TeamWidget())

class WaitingReceiver : Receiver(WaitingWidget())

class DayReceiver : Receiver(DayWidget())

class TasksReceiver : Receiver(TasksWidget())

class HabitReceiver : Receiver(HabitWidget())

class MedicineReceiver : Receiver(MedicineWidget())

class ParcelReceiver : Receiver(ParcelWidget())

class BillReceiver : Receiver(BillWidget())

class MenuReceiver : Receiver(MenuWidget())

class ShoppingReceiver : Receiver(ShoppingWidget())

class BoardReceiver : Receiver(BoardWidget())

class ProgressReceiver : Receiver(ProgressWidget())

class MoneyReceiver : Receiver(MoneyWidget())

class WeekReceiver : Receiver(WeekWidget())

class MorningReceiver : Receiver(MorningWidget())

private class Kind(
    val widget: Glance,
    val receiver: Class<out Receiver>,
    val made: () -> Widget,
)

private val KINDS =
    listOf(
        Kind(Glance.Ask, AskReceiver::class.java, ::AskWidget),
        Kind(Glance.Bot, BotReceiver::class.java, ::BotWidget),
        Kind(Glance.Team, TeamReceiver::class.java, ::TeamWidget),
        Kind(Glance.Waiting, WaitingReceiver::class.java, ::WaitingWidget),
        Kind(Glance.Day, DayReceiver::class.java, ::DayWidget),
        Kind(Glance.Tasks, TasksReceiver::class.java, ::TasksWidget),
        Kind(Glance.Habit, HabitReceiver::class.java, ::HabitWidget),
        Kind(Glance.Medicine, MedicineReceiver::class.java, ::MedicineWidget),
        Kind(Glance.Parcel, ParcelReceiver::class.java, ::ParcelWidget),
        Kind(Glance.Bill, BillReceiver::class.java, ::BillWidget),
        Kind(Glance.Menu, MenuReceiver::class.java, ::MenuWidget),
        Kind(Glance.Shopping, ShoppingReceiver::class.java, ::ShoppingWidget),
        Kind(Glance.Board, BoardReceiver::class.java, ::BoardWidget),
        Kind(Glance.Progress, ProgressReceiver::class.java, ::ProgressWidget),
        Kind(Glance.Money, MoneyReceiver::class.java, ::MoneyWidget),
        Kind(Glance.Week, WeekReceiver::class.java, ::WeekWidget),
        Kind(Glance.Morning, MorningReceiver::class.java, ::MorningWidget),
    )

/** Whether the home screen takes a widget offered by the app. */
fun canPin(context: Context): Boolean = AppWidgetManager.getInstance(context).isRequestPinAppWidgetSupported

/** Asks the system to put one on the screen: it shows it to the person, who says whether. */
fun pin(
    context: Context,
    widget: Glance,
): Boolean {
    val receiver = KINDS.first { it.widget == widget }.receiver
    return AppWidgetManager.getInstance(context).requestPinAppWidget(ComponentName(context, receiver), null, null)
}

/** Which widget an `appWidgetId` is of. */
fun widgetOf(
    context: Context,
    appWidgetId: Int,
): Glance? {
    val provider = AppWidgetManager.getInstance(context).getAppWidgetInfo(appWidgetId)?.provider ?: return null
    return KINDS.find { it.receiver.name == provider.className }?.widget
}

/** The kinds of widget that are on a screen. */
fun placed(context: Context): Set<Glance> {
    val manager = AppWidgetManager.getInstance(context)
    return KINDS
        .filter { manager.getAppWidgetIds(ComponentName(context, it.receiver)).isNotEmpty() }
        .map { it.widget }
        .toSet()
}

/** Draws again, at once, all that are on a screen. */
suspend fun redraw(context: Context) {
    context.graph.shelf.changed()
    val shown = placed(context)
    KINDS.filter { it.widget in shown }.forEach { it.made().updateAll(context) }
}
