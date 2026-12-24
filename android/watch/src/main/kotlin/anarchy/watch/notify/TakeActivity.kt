// The way in of "Atender" on the notice of a ring. Not exported: an address or another app cannot
// make the watch listen.
package anarchy.watch.notify

import anarchy.watch.MainActivity
import anarchy.watch.graph
import android.app.Activity
import android.content.Intent
import android.os.Bundle

class TakeActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        graph.answering = intent.getStringExtra(RING)
        Notices.rang(this)
        val flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_SINGLE_TOP
        startActivity(Intent(this, MainActivity::class.java).addFlags(flags))
        finish()
    }

    companion object {
        const val RING = "ring"
    }
}
