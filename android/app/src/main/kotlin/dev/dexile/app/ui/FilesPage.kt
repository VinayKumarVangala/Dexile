package dev.dexile.app.ui

import android.text.format.Formatter
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.dexile.app.MainViewModel
import dev.dexile.app.R
import dev.dexile.app.net.FileTransfer
import dev.dexile.app.net.TransferStatus
import dev.dexile.protocol.Capabilities
import dev.dexile.protocol.OfferedFile

@Composable
fun FilesPage(
    model: MainViewModel,
    capabilities: Capabilities,
) {
    val offered by model.offered.collectAsStateWithLifecycle()
    val transfers by model.transfers.collectAsStateWithLifecycle()
    var saving by remember { mutableStateOf<OfferedFile?>(null) }
    val context = LocalContext.current
    val pick = rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments(), model::upload)
    val save =
        rememberLauncherForActivityResult(
            ActivityResultContracts.CreateDocument("application/octet-stream"),
        ) { target ->
            val file = saving
            saving = null
            if (target != null && file != null) model.download(file, target)
        }
    LaunchedEffect(Unit) { model.refreshFiles() }

    fun size(bytes: Long) = Formatter.formatShortFileSize(context, bytes)

    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Panel {
            Heading("Send to PC")
            Button(
                { pick.launch(arrayOf("*/*")) },
                Modifier.fillMaxWidth().heightIn(min = 52.dp),
                enabled = capabilities.flags.filesUpload,
            ) {
                Glyph(R.drawable.ic_upload)
                Text("Choose files", Modifier.padding(start = 10.dp))
            }
            Note("Each file can be up to ${size(capabilities.limits.maxFileBytes)}.")
        }
        if (transfers.isNotEmpty()) {
            Panel {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Heading("Transfers", Modifier.weight(1f))
                    if (transfers.any { !it.isActive }) {
                        TextButton(model::clearFinishedTransfers) { Text("Clear finished") }
                    }
                }
                for (transfer in transfers) TransferRow(transfer, ::size) { model.cancelTransfer(transfer.id) }
            }
        }
        Panel {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Heading("Receive from PC", Modifier.weight(1f))
                TextButton(model::refreshFiles) { Text("Refresh") }
            }
            for (file in offered.orEmpty()) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Badge(R.drawable.ic_file)
                    Column(Modifier.weight(1f).padding(horizontal = 14.dp)) {
                        Text(file.name.value)
                        Note(size(file.size))
                    }
                    FilledTonalButton(
                        {
                            saving = file
                            save.launch(file.name.value)
                        },
                        enabled = capabilities.flags.filesDownload,
                    ) { Text("Save") }
                }
            }
            if (offered?.isEmpty() == true) Note("Add files in DEXILE on the computer, then tap Refresh.")
        }
    }
}

@Composable
private fun TransferRow(
    transfer: FileTransfer,
    size: (Long) -> String,
    onCancel: () -> Unit,
) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        Badge(if (transfer.toComputer) R.drawable.ic_upload else R.drawable.ic_download)
        Column(Modifier.weight(1f).padding(start = 14.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Text(transfer.name)
            val fraction = if (transfer.size == 0L) 0f else transfer.done.toFloat() / transfer.size
            if (transfer.isActive) LinearProgressIndicator({ fraction }, Modifier.fillMaxWidth())
            Text(
                when (transfer.status) {
                    TransferStatus.Waiting -> {
                        "Waiting"
                    }

                    TransferStatus.Running -> {
                        "${(fraction * 100).toInt()}% of ${size(transfer.size)}, ${size(transfer.bytesPerSecond)}/s"
                    }

                    TransferStatus.Done -> {
                        if (transfer.toComputer) "Sent" else "Saved"
                    }

                    TransferStatus.Failed -> {
                        transfer.problem ?: "Failed"
                    }

                    TransferStatus.Cancelled -> {
                        "Cancelled"
                    }
                },
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                style = MaterialTheme.typography.bodyMedium,
            )
        }
        if (transfer.isActive) TextButton(onCancel) { Text("Cancel") }
    }
}
