// The call that comes in over a locked screen. It shows who calls and, once taken, only the time and
// the buttons: nothing of what is said. Unlocked, the app itself takes over. Not exported: only the
// notice of the app opens it, so no other app can answer a call.
package anarchy.app.call

import anarchy.app.EXTRA_PLACE
import anarchy.app.MainActivity
import anarchy.app.graph
import anarchy.app.notify.Notices
import anarchy.app.screens.OnLockedScreen
import anarchy.app.screens.Refused
import anarchy.app.screens.RingingScreen
import anarchy.shared.contract.Ringing
import anarchy.shared.look.AnarchyTheme
import anarchy.shared.look.LocalWords
import android.Manifest
import android.app.KeyguardManager
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue

class RingActivity : ComponentActivity() {
    /** Answered, by the notice or by the button, and not yet taken. */
    private var answered by mutableStateOf(false)

    /** The person did not let the app use the microphone: said with the way to where it is allowed. */
    private var refused by mutableStateOf(false)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setShowWhenLocked(true)
        setTurnScreenOn(true)
        answered = intent.action == ANSWER
        val graph = graph
        setContent {
            Answering()
            val session = graph.session
            val call = graph.call
            if (session == null || call == null) {
                LaunchedEffect(Unit) { finish() }
                return@setContent
            }
            val state by session.state.collectAsState()
            val view by call.view.collectAsState()
            AnarchyTheme(graph.choices.theme, graph.words()) {
                if (view.ringing) {
                    val ringing = state.phone.ringing ?: Ringing("", call.agentId, call.conversationId)
                    RingingScreen(null, state, ringing, { answered = true }, call::hangUp) {
                        if (refused) Refused(LocalWords.current.app_noMicrophone)
                    }
                } else {
                    OnLockedScreen(state, call)
                }
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        if (intent.action == ANSWER) answered = true
    }

    /** The microphone is asked for now, by who never called before. */
    @Composable
    private fun Answering() {
        val asking =
            rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { given ->
                refused = !given
                if (given) take()
            }
        LaunchedEffect(answered) {
            if (!answered) return@LaunchedEffect
            answered = false
            if (checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED) {
                take()
            } else {
                asking.launch(Manifest.permission.RECORD_AUDIO)
            }
        }
    }

    private fun take() {
        val call = graph.call ?: return finish()
        call.answer()
        if (!getSystemService(KeyguardManager::class.java).isKeyguardLocked) {
            val screen =
                Intent(this, MainActivity::class.java)
                    .putExtra(EXTRA_PLACE, Notices.callPlace(call.conversationId))
                    .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            startActivity(screen)
            finish()
        }
    }

    companion object {
        const val ANSWER = "anarchy.app.ANSWER"
    }
}
