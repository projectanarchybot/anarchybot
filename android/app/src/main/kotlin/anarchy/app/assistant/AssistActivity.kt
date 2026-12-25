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

    // The system only asks to unlock for a screen that is seen.
    override fun onAttachedToWindow() {
        super.onAttachedToWindow()
        if (asked) return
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
