// The camera looking for the drawing of "Entrar em outro aparelho". The pictures are read on the
// device and thrown away.
package anarchy.app.screens

import androidx.camera.core.CameraSelector
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.ImageProxy
import androidx.camera.core.Preview
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.camera.view.PreviewView
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.lifecycle.compose.LocalLifecycleOwner
import anarchy.app.ui.Button
import anarchy.app.ui.Say
import anarchy.shared.look.LocalWords
import com.google.zxing.BarcodeFormat
import com.google.zxing.BinaryBitmap
import com.google.zxing.DecodeHintType
import com.google.zxing.NotFoundException
import com.google.zxing.PlanarYUVLuminanceSource
import com.google.zxing.common.HybridBinarizer
import com.google.zxing.qrcode.QRCodeReader
import java.util.concurrent.Executors

/** Only the plane of light is needed, which is the first. */
private class Reader(
    private val onRead: (String) -> Unit,
) : ImageAnalysis.Analyzer {
    private val reader = QRCodeReader()
    private val hints = mapOf(DecodeHintType.POSSIBLE_FORMATS to listOf(BarcodeFormat.QR_CODE))

    override fun analyze(image: ImageProxy) {
        image.use {
            val plane = it.planes[0]
            val bytes = ByteArray(plane.buffer.remaining()).also(plane.buffer::get)
            val source = PlanarYUVLuminanceSource(bytes, plane.rowStride, it.height, 0, 0, it.width, it.height, false)
            try {
                onRead(reader.decode(BinaryBitmap(HybridBinarizer(source)), hints).text)
            } catch (_: NotFoundException) {
                // Nothing in this picture: the next one may have it.
            } catch (_: com.google.zxing.ReaderException) {
                // Half a drawing reads as a broken one.
            }
        }
    }
}

@Composable
fun ScanScreen(
    onRead: (String) -> Unit,
    onClose: () -> Unit,
) {
    val context = LocalContext.current
    val owner = LocalLifecycleOwner.current
    val w = LocalWords.current
    val view = remember { PreviewView(context) }
    DisposableEffect(owner) {
        val worker = Executors.newSingleThreadExecutor()
        val main = context.mainExecutor
        var done = false
        var cameras: ProcessCameraProvider? = null
        val future = ProcessCameraProvider.getInstance(context)
        future.addListener({
            val provider = future.get()
            cameras = provider
            val preview = Preview.Builder().build().also { it.surfaceProvider = view.surfaceProvider }
            val analysis = ImageAnalysis.Builder().setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST).build()
            analysis.setAnalyzer(
                worker,
                Reader { text ->
                    main.execute {
                        // The drawing of another thing is not followed anywhere.
                        if (!done && "/enter?" in text) {
                            done = true
                            onRead(text)
                        }
                    }
                },
            )
            provider.unbindAll()
            provider.bindToLifecycle(owner, CameraSelector.DEFAULT_BACK_CAMERA, preview, analysis)
        }, main)
        onDispose {
            cameras?.unbindAll()
            worker.shutdown()
        }
    }
    Column(Modifier.fillMaxSize().padding(20.dp)) {
        Say(w.app_scanText, Modifier.padding(bottom = 16.dp))
        Box(Modifier.weight(1f).fillMaxWidth()) { AndroidView({ view }, Modifier.fillMaxSize()) }
        Button(w.app_typeInstead, onClose, Modifier.fillMaxWidth().padding(top = 16.dp))
    }
}
