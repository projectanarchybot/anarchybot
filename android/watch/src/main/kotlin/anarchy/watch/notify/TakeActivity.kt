// The way in of "Atender" on the notice of a ring. Not exported: an address or another app cannot
// make the watch listen.
package anarchy.watch.notify

import anarchy.watch.graph
import android.app.Activity
import android.os.Bundle

class TakeActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        graph.answering = intent.getStringExtra(RING)
        Notices.rang(this)
        // As a touch on its icon: the app comes to the front as it was.
        startActivity(requireNotNull(packageManager.getLaunchIntentForPackage(packageName)))
        finish()
    }

    companion object {
        const val RING = "ring"
    }
}
