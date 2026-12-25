package dev.dexile.app.ui

import androidx.activity.compose.BackHandler
import androidx.annotation.DrawableRes
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.isImeVisible
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.dexile.app.Link
import dev.dexile.app.MainViewModel
import dev.dexile.app.R
import dev.dexile.protocol.ConflictPolicy

@Composable
fun DexileApp(model: MainViewModel) {
    val link by model.link.collectAsStateWithLifecycle()
    val message by model.message.collectAsStateWithLifecycle()
    var scanning by rememberSaveable { mutableStateOf(false) }

    Surface(Modifier.fillMaxSize()) {
        Column(Modifier.safeDrawingPadding()) {
            message?.let { Message(it, model::dismissMessage) }
            when (val current = link) {
                Link.Disconnected -> {
                    if (scanning) {
                        BackHandler { scanning = false }
                        ScanScreen(
                            onCode = {
                                scanning = false
                                model.pairWithQr(it)
                            },
                            onCancel = { scanning = false },
                        )
                    } else {
                        HostsScreen(model, onScan = { scanning = true })
                    }
                }

                is Link.Connecting -> {
                    Waiting("Connecting to ${current.name}…", model::disconnect)
                }

                is Link.Comparing -> {
                    CompareCode(current, model)
                }

                is Link.Connected -> {
                    ConnectedScreen(current, model)
                }
            }
        }
    }
}

@Composable
private fun Message(
    text: String,
    onDismiss: () -> Unit,
) {
    Surface(
        Modifier.fillMaxWidth().padding(12.dp),
        shape = MaterialTheme.shapes.medium,
        color = MaterialTheme.colorScheme.tertiaryContainer,
    ) {
        Row(Modifier.padding(start = 16.dp), verticalAlignment = Alignment.CenterVertically) {
            Text(
                text,
                Modifier.weight(1f).padding(vertical = 12.dp).semantics { liveRegion = LiveRegionMode.Polite },
            )
            TextButton(onDismiss) { Text("Dismiss", color = MaterialTheme.colorScheme.onTertiaryContainer) }
        }
    }
}

@Composable
private fun Waiting(
    text: String,
    onCancel: () -> Unit,
) {
    BackHandler(onBack = onCancel)
    Column(
        Modifier.fillMaxSize().padding(24.dp),
        verticalArrangement = Arrangement.spacedBy(20.dp, Alignment.CenterVertically),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        LinkArt()
        Text(text, style = MaterialTheme.typography.titleLarge)
        OutlinedButton(onCancel) { Text("Cancel") }
    }
}

@Composable
private fun CompareCode(
    state: Link.Comparing,
    model: MainViewModel,
) {
    BackHandler(onBack = model::disconnect)
    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(24.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Text(
            "Compare the codes",
            Modifier.semantics { heading() },
            style = MaterialTheme.typography.headlineSmall,
            fontWeight = FontWeight.SemiBold,
        )
        Text("DEXILE on ${state.name} must show exactly this code.")
        Panel {
            Text(
                state.code,
                Modifier.fillMaxWidth(),
                color = MaterialTheme.colorScheme.primary,
                fontSize = 44.sp,
                fontWeight = FontWeight.SemiBold,
                letterSpacing = 6.sp,
                textAlign = TextAlign.Center,
            )
        }
        if (state.approved) {
            Text("Now approve this phone on the computer.", style = MaterialTheme.typography.titleMedium)
            CircularProgressIndicator()
        } else {
            Text("If the codes are different, cancel. Another device may be interfering.")
            Button(model::approveCode, Modifier.fillMaxWidth()) { Text("The codes match") }
        }
        OutlinedButton(model::disconnect, Modifier.fillMaxWidth()) { Text("Cancel") }
    }
}

private enum class Page(
    val title: String,
    @param:DrawableRes val icon: Int,
) {
    Touchpad("Touchpad", R.drawable.ic_touchpad),
    Keyboard("Keyboard", R.drawable.ic_keyboard),
    Clipboard("Clipboard", R.drawable.ic_clipboard),
    Files("Files", R.drawable.ic_file),
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun ConnectedScreen(
    state: Link.Connected,
    model: MainViewModel,
) {
    var page by rememberSaveable { mutableStateOf(Page.Touchpad) }
    var leaving by rememberSaveable { mutableStateOf(false) }
    val conflict by model.conflict.collectAsStateWithLifecycle()
    BackHandler { if (page == Page.Touchpad) leaving = true else page = Page.Touchpad }

    Column(Modifier.fillMaxSize()) {
        Row(
            Modifier.fillMaxWidth().padding(start = 20.dp, end = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(Modifier.size(10.dp).background(MaterialTheme.colorScheme.primary, CircleShape))
            Column(Modifier.weight(1f).padding(horizontal = 12.dp, vertical = 8.dp)) {
                Text(
                    state.host.name,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.SemiBold,
                )
                Text(
                    "Connected",
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    style = MaterialTheme.typography.bodySmall,
                )
            }
            TextButton({ leaving = true }) { Text("Disconnect") }
        }
        val flags = state.capabilities.flags
        Box(Modifier.weight(1f)) {
            when (page) {
                Page.Touchpad -> TouchpadPage(model, flags)
                Page.Keyboard -> KeyboardPage(model, flags)
                Page.Clipboard -> ClipboardPage(model, state.host.name, flags)
                Page.Files -> FilesPage(model, state.capabilities)
            }
        }
        // The phone's keyboard needs the space more.
        if (!WindowInsets.isImeVisible) {
            NavigationBar(windowInsets = WindowInsets(0)) {
                for (item in Page.entries) {
                    NavigationBarItem(
                        page == item,
                        onClick = { page = item },
                        icon = { Glyph(item.icon) },
                        label = { Text(item.title) },
                    )
                }
            }
        }
    }

    if (leaving) {
        AlertDialog(
            onDismissRequest = { leaving = false },
            title = { Text("Disconnect from ${state.host.name}?") },
            text = { Text("Transfers in progress will stop.") },
            confirmButton = {
                TextButton({
                    leaving = false
                    model.disconnect()
                }) { Text("Disconnect") }
            },
            dismissButton = { TextButton({ leaving = false }) { Text("Stay connected") } },
        )
    }
    conflict?.let {
        AlertDialog(
            onDismissRequest = { it.answer.complete(null) },
            title = { Text("File already exists") },
            text = { Text("The computer already has a file named ${it.name}.") },
            confirmButton = {
                TextButton({ it.answer.complete(ConflictPolicy.Rename) }) { Text("Keep both") }
                TextButton({ it.answer.complete(ConflictPolicy.Replace) }) { Text("Replace") }
            },
            dismissButton = { TextButton({ it.answer.complete(null) }) { Text("Skip") } },
        )
    }
}
