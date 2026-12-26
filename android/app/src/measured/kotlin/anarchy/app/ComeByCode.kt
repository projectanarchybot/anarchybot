// How a measure comes in: the app asks for an account, which the service imitated for it has none of.
// Only the two builds that are measured have this.
package anarchy.app

import anarchy.shared.link.Entry
import android.app.Activity
import android.content.Intent
import android.os.Bundle
import kotlin.concurrent.thread

class ComeByCode : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val origin = requireNotNull(intent.getStringExtra("origin"))
        val code = requireNotNull(intent.getStringExtra("code"))
        thread {
            val entry = graph.door().enter(origin, code)
            runOnUiThread {
                (entry as? Entry.In)?.let { graph.enter(it.server) }
                startActivity(Intent(this, MainActivity::class.java))
                finish()
            }
        }
    }
}
