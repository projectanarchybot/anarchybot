// "Ao colocar na tela": which bot, and what may show. Asked again by the same page.
package anarchy.app.widgets

import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.Look
import anarchy.app.ui.Say
import anarchy.app.ui.Switch
import anarchy.app.ui.Title
import anarchy.shared.contract.Agent
import anarchy.shared.generated.Icons
import anarchy.shared.generated.LetterSizes
import anarchy.shared.glance.ALL_BOTS
import anarchy.shared.glance.Bots
import anarchy.shared.glance.Choice
import anarchy.shared.glance.Glance
import anarchy.shared.look.AnarchyTheme
import anarchy.shared.look.BotFace
import anarchy.shared.look.Icon
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import anarchy.shared.look.named
import anarchy.shared.state.TeamState
import android.appwidget.AppWidgetManager
import android.content.Context
import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch

/** Not exported: the system opens it in the name of the app. */
class ConfigureActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val id = intent.getIntExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, AppWidgetManager.INVALID_APPWIDGET_ID)
        val widget = widgetOf(this, id)
        val session = graph.session
        // Nothing to choose from yet: the widget itself says what to do first.
        if (widget == null ||
            session == null ||
            (
                widget.needsBot &&
                    session.state.value.bots
                        .isEmpty()
            )
        ) {
            finishWith(id)
            return
        }
        enableEdgeToEdge()
        setContent {
            AnarchyTheme(graph.choices.theme, graph.words()) {
                val state by session.state.collectAsState()
                Page(widget, state, graph.shelf.choice(id)) { bot, text, money ->
                    graph.shelf.choose(id, Choice(session.server.origin, state.me, bot, text, money))
                    Looks.schedule(this)
                    Looks.soon(this)
                    graph.scope.launch { redraw(applicationContext) }
                    finishWith(id)
                }
            }
        }
    }

    private fun finishWith(appWidgetId: Int) {
        setResult(RESULT_OK, Intent().putExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, appWidgetId))
        finish()
    }

    companion object {
        fun intent(
            context: Context,
            appWidgetId: Int,
        ): Intent =
            Intent(context, ConfigureActivity::class.java)
                .putExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, appWidgetId)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
    }
}

@Composable
private fun Page(
    widget: Glance,
    state: TeamState,
    before: Choice?,
    put: (String?, Boolean, Boolean) -> Unit,
) {
    val colors = LocalColors.current
    val words = LocalWords.current
    var bot by rememberSaveable { mutableStateOf(before?.bot) }
    var text by rememberSaveable { mutableStateOf(before?.text ?: true) }
    var money by rememberSaveable { mutableStateOf(before?.money ?: false) }
    Column(
        Modifier
            .fillMaxSize()
            .background(colors.window)
            .safeDrawingPadding()
            .padding(16.dp),
        Arrangement.spacedBy(16.dp),
    ) {
        Column(Modifier.weight(1f).verticalScroll(rememberScrollState()), Arrangement.spacedBy(8.dp)) {
            if (widget.choose != Bots.None) {
                Title(words.app_whichBot)
                state.bots.forEach { one -> Option(one.name, bot == one.id, { bot = one.id }) { Face(one) } }
                if (widget.choose == Bots.OneOrAll) {
                    Option(words.app_allBots, bot == ALL_BOTS, { bot = ALL_BOTS }) {
                        Row(Modifier.size(width = 56.dp, height = 36.dp), Arrangement.spacedBy((-16).dp)) {
                            state.bots.take(2).forEach { Face(it) }
                        }
                    }
                }
            }
            if (widget.asksText || widget.asksMoney) {
                Title(words.app_whatShows, size = LetterSizes.s18)
                Card {
                    if (widget.asksText) Switch(words.app_requestText, text, words.app_requestTextNote) { text = it }
                    if (widget.asksMoney) Switch(words.app_moneyShown, money, words.app_moneyShownNote) { money = it }
                }
            }
        }
        Button(
            words.app_putOnScreen,
            { put(bot, text, money) },
            Modifier.fillMaxWidth(),
            Look.Strong,
            enabled = widget.choose == Bots.None || bot == ALL_BOTS || state.bots.any { it.id == bot },
        )
    }
}

@Composable
private fun Face(bot: Agent) = BotFace(bot.shape, LocalColors.current.named(bot.color), size = 36.dp)

/** One of the bots to choose, marked when it is the one. */
@Composable
private fun Option(
    name: String,
    chosen: Boolean,
    choose: () -> Unit,
    face: @Composable () -> Unit,
) {
    val colors = LocalColors.current
    Card(
        Modifier.selectable(chosen, role = Role.RadioButton, onClick = choose),
        edge = if (chosen) colors.blue else colors.line,
        padding = 14.dp,
    ) {
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
            face()
            Say(name, Modifier.weight(1f))
            if (chosen) {
                Box(Modifier.size(24.dp).background(colors.blue, CircleShape), Alignment.Center) {
                    Icon(Icons.check, Color.White, size = 14.dp)
                }
            }
        }
    }
}
