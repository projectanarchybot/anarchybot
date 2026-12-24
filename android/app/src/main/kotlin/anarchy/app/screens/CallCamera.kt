// The camera of a call: on only while its button is, and only while its screen is seen.
package anarchy.app.screens

import anarchy.app.MainActivity
import anarchy.app.call.LiveCall
import anarchy.app.call.Showing
import anarchy.app.graph
import anarchy.app.ui.Button
import anarchy.app.ui.Card
import anarchy.app.ui.Look
import anarchy.app.ui.Say
import anarchy.shared.generated.LetterSizes
import anarchy.shared.look.LocalColors
import anarchy.shared.look.LocalWords
import android.Manifest
import android.content.pm.PackageManager
import android.util.Size
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.camera.core.CameraSelector
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.Preview
import androidx.camera.core.resolutionselector.ResolutionSelector
import androidx.camera.core.resolutionselector.ResolutionStrategy
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.camera.view.PreviewView
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import java.util.concurrent.Executors

/** What the camera is asked for, and whether the person refused it. */
class CameraAsk(
    private val call: LiveCall,
    private val allowed: () -> Boolean,
    private val ask: () -> Unit,
) {
    var refused by mutableStateOf(false)
        private set

    fun press() {
        refused = false
        when {
            call.view.value.showing -> call.show(false)
            allowed() -> call.show(true)
            else -> ask()
        }
    }

    fun answered(given: Boolean) {
        if (given) call.show(true) else refused = true
    }

    fun seen() {
        refused = false
    }
}

/** The camera is asked for only when its button is pressed. */
@Composable
fun rememberCamera(
    activity: MainActivity,
    call: LiveCall,
): CameraAsk {
    var made by remember { mutableStateOf<CameraAsk?>(null) }
    val asking = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { made?.answered(it) }
    return remember(call) {
        CameraAsk(
            call,
            { activity.checkSelfPermission(Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED },
            { asking.launch(Manifest.permission.CAMERA) },
        ).also { made = it }
    }
}

/** What is being shown, small, with the button that stops it. */
@Composable
fun ShowingCard(
    activity: MainActivity,
    call: LiveCall,
    name: String,
) {
    val w = LocalWords.current
    val graph = activity.graph
    val context = LocalContext.current
    val owner = LocalLifecycleOwner.current
    val now by call.view.collectAsState()
    val view = remember { PreviewView(context).apply { implementationMode = PreviewView.ImplementationMode.COMPATIBLE } }
    val showing = remember(call) { Showing { jpeg -> graph.tell { if (call.view.value.showing) picture(jpeg) } } }
    LaunchedEffect(now.returned) { showing.forget() }

    DisposableEffect(owner, call) {
        val worker = Executors.newSingleThreadExecutor()
        val preview = Preview.Builder().build().also { it.surfaceProvider = view.surfaceProvider }
        val size =
            ResolutionSelector
                .Builder()
                .setResolutionStrategy(
                    ResolutionStrategy(Size(1280, 960), ResolutionStrategy.FALLBACK_RULE_CLOSEST_LOWER_THEN_HIGHER),
                ).build()
        val analysis =
            ImageAnalysis
                .Builder()
                .setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST)
                .setResolutionSelector(size)
                .build()
        analysis.setAnalyzer(worker, showing)
        var cameras: ProcessCameraProvider? = null
        var gone = false
        val future = ProcessCameraProvider.getInstance(context)
        future.addListener({
            if (gone) return@addListener
            try {
                val provider = future.get()
                cameras = provider
                provider.bindToLifecycle(owner, CameraSelector.DEFAULT_BACK_CAMERA, preview, analysis)
            } catch (_: Exception) {
                // A phone without a camera at the back, or one another app holds.
                call.show(false)
            }
        }, context.mainExecutor)
        // Out of sight, it is off, and its button says so.
        val watch = LifecycleEventObserver { _, event -> if (event == Lifecycle.Event.ON_STOP) call.show(false) }
        owner.lifecycle.addObserver(watch)
        onDispose {
            gone = true
            owner.lifecycle.removeObserver(watch)
            cameras?.unbind(preview, analysis)
            worker.shutdown()
            call.show(false)
        }
    }

    Card(radius = 20.dp, padding = 12.dp) {
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
            AndroidView(
                { view },
                Modifier.size(112.dp, 80.dp).clip(RoundedCornerShape(12.dp)).semantics { contentDescription = w.call_showingPreview },
            )
            Column(Modifier.weight(1f)) {
                Say(w.call_showingCamera, weight = FontWeight.SemiBold)
                Say(w.call_seeing(name), size = LetterSizes.s13, color = LocalColors.current.muted)
            }
            Button(w.call_stopShowing, { call.show(false) }, look = Look.Strong, height = 44.dp)
        }
    }
}
