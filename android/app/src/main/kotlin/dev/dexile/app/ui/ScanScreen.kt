package dev.dexile.app.ui

import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.camera.core.CameraSelector
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.ImageProxy
import androidx.camera.core.Preview
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.camera.lifecycle.awaitInstance
import androidx.camera.view.PreviewView
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Button
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.content.ContextCompat
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.compose.LocalLifecycleOwner
import com.google.zxing.BinaryBitmap
import com.google.zxing.PlanarYUVLuminanceSource
import com.google.zxing.ReaderException
import com.google.zxing.common.HybridBinarizer
import com.google.zxing.qrcode.QRCodeReader
import kotlinx.coroutines.awaitCancellation
import java.util.concurrent.Executors

@Composable
fun ScanScreen(
    onCode: (String) -> Unit,
    onCancel: () -> Unit,
) {
    val context = LocalContext.current
    var allowed by remember {
        val state = ContextCompat.checkSelfPermission(context, Manifest.permission.CAMERA)
        mutableStateOf(state == PackageManager.PERMISSION_GRANTED)
    }
    val ask = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { allowed = it }
    LaunchedEffect(Unit) { if (!allowed) ask.launch(Manifest.permission.CAMERA) }

    Column(Modifier.fillMaxSize().padding(20.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
        Heading("Scan the code in DEXILE Host")
        if (allowed) {
            Camera(onCode, Modifier.weight(1f).fillMaxWidth())
        } else {
            Text("DEXILE uses the camera only to read the pairing code. You can also pair without it.")
            Button({ ask.launch(Manifest.permission.CAMERA) }) { Text("Allow camera") }
        }
        OutlinedButton(onCancel, Modifier.fillMaxWidth()) { Text("Cancel") }
    }
}

@Composable
private fun Camera(
    onCode: (String) -> Unit,
    modifier: Modifier,
) {
    val context = LocalContext.current
    val owner = LocalLifecycleOwner.current
    val report by rememberUpdatedState(onCode)
    val view = remember { PreviewView(context) }
    LaunchedEffect(owner) { runCamera(context, owner, view) { report(it) } }
    AndroidView({ view }, modifier.clipToBounds())
}

private suspend fun runCamera(
    context: Context,
    owner: LifecycleOwner,
    view: PreviewView,
    onCode: (String) -> Unit,
) {
    val provider = ProcessCameraProvider.awaitInstance(context)
    val worker = Executors.newSingleThreadExecutor()
    val main = ContextCompat.getMainExecutor(context)
    val preview = Preview.Builder().build().apply { surfaceProvider = view.surfaceProvider }
    val analysis = ImageAnalysis.Builder().build()
    var finished = false
    analysis.setAnalyzer(worker) { image ->
        val text = image.use(::readQrCode)
        if (text != null) {
            main.execute {
                if (!finished) {
                    finished = true
                    onCode(text)
                }
            }
        }
    }
    try {
        provider.bindToLifecycle(owner, CameraSelector.DEFAULT_BACK_CAMERA, preview, analysis)
        awaitCancellation()
    } finally {
        finished = true
        analysis.clearAnalyzer()
        provider.unbind(preview, analysis)
        worker.shutdown()
    }
}

/** Reads a QR code from the brightness part of a camera image. */
private fun readQrCode(image: ImageProxy): String? {
    val plane = image.planes[0]
    // The last row can be shorter than the others.
    val data = ByteArray(plane.rowStride * image.height)
    plane.buffer.get(data, 0, minOf(data.size, plane.buffer.remaining()))
    val source =
        PlanarYUVLuminanceSource(data, plane.rowStride, image.height, 0, 0, image.width, image.height, false)
    return try {
        QRCodeReader().decode(BinaryBitmap(HybridBinarizer(source))).text
    } catch (_: ReaderException) {
        null
    }
}
