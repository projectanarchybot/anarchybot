// A button of a widget against the real server: pressed twice, without network and refused.
package anarchy.app

import anarchy.app.widgets.ActionReceiver
import anarchy.app.widgets.Looks
import anarchy.shared.contract.Command
import anarchy.shared.contract.Commands
import anarchy.shared.contract.Frame
import anarchy.shared.contract.Item
import anarchy.shared.contract.Wire
import anarchy.shared.glance.Act
import anarchy.shared.glance.Deed
import android.content.Context
import android.os.SystemClock
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import java.time.LocalDate
import java.util.UUID

private const val PATIENCE_MS = 30_000L
private const val LOOK_MS = 100L

private fun Graph.reply(command: Command): Frame.Reply =
    runBlocking {
        val said = CompletableDeferred<Frame.Reply>()
        tell { ask(command) { said.complete(it) } }
        withTimeout(PATIENCE_MS) { said.await() }
    }

private fun Graph.tasks(done: Boolean): List<Item> {
    val items = reply(Commands.itemsOfKind("task", 0, done)).body["items"] ?: return emptyList()
    return Wire.decodeFromJsonElement(ListSerializer(Item.serializer()), items)
}

private fun until(
    otherwise: String,
    holds: () -> Boolean,
) {
    val end = SystemClock.uptimeMillis() + PATIENCE_MS
    while (!holds()) {
        assertTrue(otherwise, SystemClock.uptimeMillis() < end)
        SystemClock.sleep(LOOK_MS)
    }
}

fun pressingAWidget(
    context: Context,
    wall: Wall,
) {
    val graph = context.graph
    val session = requireNotNull(graph.session)
    val server = session.server.origin
    val person = session.state.value.me
    val id = UUID.randomUUID().toString().replace("-", "")
    graph.reply(
        Commands.saveItem(
            buildJsonObject {
                put("id", id)
                put("kind", "task")
                put("title", "Ligar para o banco")
                put("date", LocalDate.now().toString())
                put("version", 0)
            },
        ),
    )
    val task = graph.tasks(done = false).single { it.id == id }

    fun press(
        act: Act,
        of: String = server,
    ) = context.sendBroadcast(ActionReceiver.intent(context, of, person, act))

    // An act of another server says nothing.
    val done = Act(Deed.Done, id, "task", task.version)
    press(done, of = "https://other.example")
    wall.shut()
    press(done)
    press(done)
    until("the press was not kept") { graph.shelf.pending.size == 1 }
    assertFalse("the server was reached through a shut wall", runBlocking { Looks.now(context) })
    assertEquals(1, graph.shelf.pending.size)

    wall.open()
    graph.tell { retryNow() }
    until("what was pressed never got there") { runBlocking { Looks.now(context) } && graph.shelf.pending.isEmpty() }
    assertEquals(1, graph.tasks(done = true).count { it.id == id })

    // Refused by the server: the widget goes back to what it holds.
    press(Act(Deed.Yes, "nothing"))
    until("a refused press stayed") { runBlocking { Looks.now(context) } && graph.shelf.pending.isEmpty() }
}
