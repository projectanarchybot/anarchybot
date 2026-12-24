// The way in of "Ligar" of a widget. Not exported, so that only the button of the app can make the
// app call: what it asks for is taken by the screen that is on.
package anarchy.app.call

import anarchy.app.MainActivity
import anarchy.app.graph
import android.app.Activity
import android.content.Context
import android.content.Intent
import android.os.Bundle

private const val BOT = "bot"

class DialActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        graph.dialing = intent.getStringExtra(BOT)
        val flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_SINGLE_TOP
        startActivity(Intent(this, MainActivity::class.java).addFlags(flags))
        finish()
    }

    companion object {
        fun intent(
            context: Context,
            bot: String,
        ): Intent = Intent(context, DialActivity::class.java).putExtra(BOT, bot).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
    }
}
