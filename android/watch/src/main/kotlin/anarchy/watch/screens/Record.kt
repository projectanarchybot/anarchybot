// Recording a meeting of the room: what is heard stays on the screen until it is ended.
package anarchy.watch.screens

import anarchy.shared.generated.Icons
import anarchy.shared.look.LocalWords
import anarchy.watch.assistant
import anarchy.watch.record.Recorder
import anarchy.watch.record.Uploads
import anarchy.watch.ui.Colors
import anarchy.watch.ui.Pill
import anarchy.watch.ui.Say
import anarchy.watch.ui.Screen
import anarchy.watch.ui.Small
import anarchy.watch.ui.Strong
import anarchy.watch.ui.Wave
import android.Manifest
import android.content.pm.PackageManager
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp

@Composable
fun Here.Record() {
    val w = LocalWords.current
    var finished by remember { mutableStateOf(false) }
    val recorder = graph.recorder

    fun begin() {
        val bot = assistant(state) ?: return
        finished = false
        graph.recorder = Recorder(activity.applicationContext, graph, bot)
    }

    val permission = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { if (it) begin() }
    Screen(gap = 10.dp) {
        if (recorder != null) {
            Row(horizontalArrangement = Arrangement.spacedBy(7.dp), verticalAlignment = Alignment.CenterVertically) {
                Box(Modifier.size(11.dp).background(Colors.red, CircleShape))
                Small(w.voice_recording)
            }
            Strong(since(recorder.since), 44f, 52f)
            Wave()
            Pill(w.app_watch_finish, strong = true, width = 122.dp) {
                recorder.finish()
                finished = true
            }
        } else {
            val waits = Uploads.waits
            if (finished && waits != null) Say(if (waits) w.app_watch_sendsLater else w.app_watch_sentRecording)
            Pill(w.app_watch_record, strong = true, width = 188.dp, icon = Icons.mic) {
                if (activity.checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED) {
                    begin()
                } else {
                    permission.launch(Manifest.permission.RECORD_AUDIO)
                }
            }
        }
    }
}
