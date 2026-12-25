package dev.dexile.app.ui

import androidx.compose.foundation.clickable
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
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.dexile.app.MainViewModel
import dev.dexile.app.R
import dev.dexile.protocol.CapabilityFlags
import java.util.Date

/** Very long text would make the screen slow. Copying always uses all of it. */
private const val PREVIEW_LENGTH = 5_000

@Composable
fun ClipboardPage(
    model: MainViewModel,
    hostName: String,
    flags: CapabilityFlags,
) {
    val pcClipboard by model.pcClipboard.collectAsStateWithLifecycle()
    val timeFormat =
        android.text.format.DateFormat
            .getTimeFormat(LocalContext.current)

    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        val wide = Modifier.fillMaxWidth().heightIn(min = 52.dp)
        Panel {
            Heading("From the computer")
            Button(model::getPcClipboard, wide, enabled = flags.clipboardReadText) {
                Glyph(R.drawable.ic_download)
                Text("Get PC Clipboard", Modifier.padding(start = 10.dp))
            }
            pcClipboard?.let { list ->
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Note("From $hostName at ${timeFormat.format(Date(list.receivedAt))}", Modifier.weight(1f))
                    TextButton(model::clearPcClipboard) { Text("Clear") }
                }
                for (text in list.items) ClipboardItem(text) { model.copyToPhone(text) }
                if (list.omitted > 0) Note("${list.omitted} more did not fit.")
                if (!list.hasHistory) {
                    Note("To see older items too, press Win + V on the computer and turn on clipboard history.")
                }
            }
        }
        Panel {
            Heading("From this phone")
            FilledTonalButton(model::sendPhoneClipboard, wide, enabled = flags.clipboardWriteText) {
                Glyph(R.drawable.ic_upload)
                Text("Send Phone Clipboard", Modifier.padding(start = 10.dp))
            }
        }
        Note("DEXILE reads a clipboard only when you tap one of these buttons. It works with text.")
    }
}

@Composable
private fun ClipboardItem(
    text: String,
    onCopy: () -> Unit,
) {
    var open by remember(text) { mutableStateOf(false) }
    Surface(
        Modifier.fillMaxWidth(),
        shape = MaterialTheme.shapes.small,
        color = MaterialTheme.colorScheme.surfaceVariant,
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f).clickable { open = !open }.padding(14.dp)) {
                Text(
                    text.take(PREVIEW_LENGTH),
                    maxLines = if (open) Int.MAX_VALUE else 3,
                    overflow = TextOverflow.Ellipsis,
                )
                if (open && text.length > PREVIEW_LENGTH) Note("Only the beginning is shown.")
            }
            TextButton(onCopy) { Text("Copy") }
        }
    }
}
