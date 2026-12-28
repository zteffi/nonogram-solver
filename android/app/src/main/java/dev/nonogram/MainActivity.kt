package dev.nonogram

import android.content.ActivityNotFoundException
import android.content.ClipData
import android.content.Intent
import android.graphics.BitmapFactory
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.widget.Toast
import androidx.activity.ComponentActivity
import androidx.activity.compose.LocalActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Image
import androidx.compose.foundation.gestures.rememberTransformableState
import androidx.compose.foundation.gestures.transformable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.unit.dp
import androidx.core.content.FileProvider
import androidx.lifecycle.viewmodel.compose.viewModel
import java.io.File
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** Where problem photos go. */
private const val DEVELOPER_EMAIL = "martin.stefanak@innovatrics.com"

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent { MaterialTheme { App() } }
    }

    /** The temporary file the camera app writes to, and its content URI. */
    fun capturePhoto(): Pair<File, Uri> {
        val file = File(cacheDir, "photos/capture.jpg").apply { parentFile?.mkdirs() }
        return file to FileProvider.getUriForFile(this, "$packageName.photos", file)
    }

    fun readPhoto(uri: Uri): ByteArray =
        contentResolver.openInputStream(uri)?.use { it.readBytes() }
            ?: error("couldn't open the photo")

    /** Opens the email app with the photo attached. Nothing is sent until the user sends the email. */
    fun emailPhoto(problem: ProblemPhoto) {
        val isJpeg = problem.photo.firstOrNull() == 0xFF.toByte()
        val file = File(cacheDir, if (isJpeg) "photos/problem.jpg" else "photos/problem.png")
        file.parentFile?.mkdirs()
        file.writeBytes(problem.photo)
        val uri = FileProvider.getUriForFile(this, "$packageName.photos", file)

        val app = packageManager.getApplicationLabel(applicationInfo)
        val version = packageManager.getPackageInfo(packageName, 0).versionName
        val email = Intent(Intent.ACTION_SEND).apply {
            // Only email apps handle mailto links.
            selector = Intent(Intent.ACTION_SENDTO, Uri.parse("mailto:"))
            putExtra(Intent.EXTRA_EMAIL, arrayOf(DEVELOPER_EMAIL))
            putExtra(Intent.EXTRA_SUBJECT, "$app: problem with a photo")
            putExtra(
                Intent.EXTRA_TEXT,
                """
                What went wrong?


                ---
                The app said: ${problem.appSaid}
                Version $version, ${Build.MODEL}, Android ${Build.VERSION.RELEASE}
                The photo's location and other metadata were removed. The developers use the photo to fix problems and to improve and test how the app reads puzzles.
                """.trimIndent(),
            )
            putExtra(Intent.EXTRA_STREAM, uri)
            clipData = ClipData.newRawUri(null, uri)
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        }
        try {
            startActivity(email)
        } catch (_: ActivityNotFoundException) {
            Toast.makeText(this, "No email app found.", Toast.LENGTH_LONG).show()
        }
    }
}

@Composable
private fun App(model: CheckViewModel = viewModel()) {
    val activity = LocalActivity.current as MainActivity
    // The capture path is fixed, so the callback rebuilds it: state kept here
    // would be lost if the activity is recreated while the camera is open.
    val takePhoto = rememberLauncherForActivityResult(ActivityResultContracts.TakePicture()) { taken ->
        val (file, uri) = activity.capturePhoto()
        if (taken) {
            model.check {
                try {
                    activity.readPhoto(uri)
                } finally {
                    file.delete()
                }
            }
        } else {
            file.delete()
        }
    }
    val pickPhoto = rememberLauncherForActivityResult(ActivityResultContracts.PickVisualMedia()) { uri ->
        if (uri != null) model.check { activity.readPhoto(uri) }
    }
    val onTakePhoto = { takePhoto.launch(activity.capturePhoto().second) }
    val onPickPhoto = {
        pickPhoto.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly))
    }

    val scope = rememberCoroutineScope()
    val onSendPhoto: () -> Unit = { scope.launch { model.problemPhoto()?.let(activity::emailPhoto) } }

    Scaffold { padding ->
        Box(Modifier.fillMaxSize().padding(padding).padding(16.dp)) {
            when (val screen = model.screen) {
                Screen.Start -> StartScreen(onTakePhoto, onPickPhoto)
                Screen.Working -> CircularProgressIndicator(Modifier.align(Alignment.Center))
                is Screen.Result -> ResultScreen(
                    screen,
                    busy = model.busy,
                    onNextHint = model::nextHint,
                    onSolve = model::solve,
                    onSendPhoto = onSendPhoto.takeIf { model.canSend },
                    onTakePhoto = {
                        model.startOver()
                        onTakePhoto()
                    },
                )
                is Screen.Error -> ErrorScreen(
                    screen,
                    onSendPhoto = onSendPhoto.takeIf { model.canSend },
                    onTakePhoto = {
                        model.startOver()
                        onTakePhoto()
                    },
                )
            }
        }
    }
}

@Composable
private fun StartScreen(onTakePhoto: () -> Unit, onPickPhoto: () -> Unit) {
    Column(
        Modifier.fillMaxSize(),
        verticalArrangement = Arrangement.spacedBy(16.dp, Alignment.CenterVertically),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text("Take a photo of a puzzle to get a hint.", style = MaterialTheme.typography.bodyLarge)
        Button(onClick = onTakePhoto) { Text("Take photo") }
        OutlinedButton(onClick = onPickPhoto) { Text("Pick from gallery") }
    }
}

@Composable
private fun ResultScreen(
    result: Screen.Result,
    busy: Boolean,
    onNextHint: () -> Unit,
    onSolve: () -> Unit,
    onSendPhoto: (() -> Unit)?,
    onTakePhoto: () -> Unit,
) {
    val overlay by produceState<ImageBitmap?>(null, result) {
        value = withContext(Dispatchers.Default) {
            val bytes = result.overlay
            val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
            BitmapFactory.decodeByteArray(bytes, 0, bytes.size, bounds)
            val options = BitmapFactory.Options().apply {
                inSampleSize = sampleSize(bounds.outWidth, bounds.outHeight)
            }
            BitmapFactory.decodeByteArray(bytes, 0, bytes.size, options)?.asImageBitmap()
        }
    }
    Column(Modifier.fillMaxSize(), verticalArrangement = Arrangement.spacedBy(16.dp)) {
        Box(Modifier.weight(1f).fillMaxWidth(), contentAlignment = Alignment.Center) {
            overlay?.let { ZoomableImage(it) } ?: CircularProgressIndicator()
        }
        Text(result.caption, style = MaterialTheme.typography.bodyLarge)
        if (result.canGoOn) {
            Button(onClick = onNextHint, Modifier.fillMaxWidth(), enabled = !busy) { Text("Next hint") }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
            if (result.canSolve) {
                OutlinedButton(onClick = onSolve, Modifier.weight(1f), enabled = !busy) { Text("Solve puzzle") }
            }
            if (onSendPhoto != null) {
                OutlinedButton(onClick = onSendPhoto, Modifier.weight(1f)) { Text("Send photo") }
            }
        }
        Button(onClick = onTakePhoto, Modifier.fillMaxWidth()) { Text("Take another photo") }
    }
}

@Composable
private fun ErrorScreen(error: Screen.Error, onSendPhoto: (() -> Unit)?, onTakePhoto: () -> Unit) {
    Column(
        Modifier.fillMaxSize(),
        verticalArrangement = Arrangement.spacedBy(16.dp, Alignment.CenterVertically),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text(error.message, style = MaterialTheme.typography.bodyLarge)
        Button(onClick = onTakePhoto) { Text("Take another photo") }
        if (onSendPhoto != null) {
            OutlinedButton(onClick = onSendPhoto) { Text("Send photo") }
        }
    }
}

/** Pinch to zoom up to 8×, and drag to pan while zoomed in. */
@Composable
private fun ZoomableImage(bitmap: ImageBitmap) {
    var scale by remember { mutableFloatStateOf(1f) }
    var offset by remember { mutableStateOf(Offset.Zero) }
    val state = rememberTransformableState { _, zoom, pan, _ ->
        scale = (scale * zoom).coerceIn(1f, 8f)
        offset = if (scale == 1f) Offset.Zero else offset + pan * scale
    }
    Image(
        bitmap,
        contentDescription = "The photo with the result drawn on it",
        modifier = Modifier
            .fillMaxSize()
            .clipToBounds()
            .transformable(state)
            .graphicsLayer(
                scaleX = scale,
                scaleY = scale,
                translationX = offset.x,
                translationY = offset.y,
            ),
    )
}
