// How a measure comes in: the app asks for an account, which the service imitated for it has none of.
// Only the two builds that are measured have this.
package anarchy.app

import anarchy.shared.contract.Commands
import anarchy.shared.link.Entry
import anarchy.shared.state.newId
import android.app.Activity
import android.content.Intent
import android.os.Bundle
import kotlin.concurrent.thread

private val SHAPES = listOf("petals", "arch", "clover", "leaf", "shield", "burst")
private val COLORS = listOf("violet", "orange", "blue", "green", "pink", "yellow")

class ComeByCode : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val origin = requireNotNull(intent.getStringExtra("origin"))
        val code = requireNotNull(intent.getStringExtra("code"))
        thread {
            val entry = graph.door().enter(origin, code)
            runOnUiThread {
                (entry as? Entry.In)?.let {
                    graph.enter(it.server)
                    fill(intent.getIntExtra("crowd", 0))
                }
                startActivity(Intent(this, MainActivity::class.java))
                finish()
            }
        }
    }

    /** Many bots, and a channel for every second one, for the measure of a long list of conversations. */
    private fun fill(bots: Int) =
        graph.tell {
            val ids = List(bots) { newId() }
            ids.forEachIndexed { at, id ->
                ask(Commands.addBot(id, "Bot $at", "Ajuda no dia a dia", SHAPES[at % SHAPES.size], COLORS[at % COLORS.size]))
            }
            for (at in 0 until bots - 1 step 2) create(listOf(ids[at], ids[at + 1]), "echo canal $at")
        }
}
