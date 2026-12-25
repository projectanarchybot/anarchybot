// On a locked phone nothing of the conversations shows: the system is asked to unlock it first, and
// only then is "Falar" opened.
package anarchy.app.assistant

import anarchy.app.EXTRA_PLACE
import android.app.Activity
import android.app.KeyguardManager
import android.content.Intent
import android.os.Bundle

class AssistActivity : Activity() {
    private var asked = false

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // Over the lock only to ask for it to be opened: it draws nothing.
        setShowWhenLocked(true)
    }

    // Asked once the screen has the focus, which over the lock is after the system finished putting
    // it there: asked before, the field of the lock comes up and is taken away with the request.
    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (!hasFocus || asked) return
        asked = true
        val keyguard = getSystemService(KeyguardManager::class.java)
        if (!keyguard.isKeyguardLocked) return talk()
        keyguard.requestDismissKeyguard(
            this,
            object : KeyguardManager.KeyguardDismissCallback() {
                override fun onDismissSucceeded() = talk()

                override fun onDismissCancelled() = finish()

                override fun onDismissError() = finish()
            },
        )
    }

    private fun talk() {
        val talk =
            Intent(this, TalkActivity::class.java)
                .putExtra(EXTRA_PLACE, "#/falar")
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        startActivity(talk)
        finish()
    }
}
