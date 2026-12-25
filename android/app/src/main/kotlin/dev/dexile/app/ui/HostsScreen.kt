package dev.dexile.app.ui

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.Image
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.dexile.app.MainViewModel
import dev.dexile.app.R
import dev.dexile.app.net.FoundHost
import dev.dexile.app.net.TrustedHost

@Composable
fun HostsScreen(
    model: MainViewModel,
    onScan: () -> Unit,
) {
    val trusted by model.hosts.collectAsStateWithLifecycle()
    val found by model.found.collectAsStateWithLifecycle()
    val onWifi by model.onWifi.collectAsStateWithLifecycle()
    val auto by model.autoConnect.collectAsStateWithLifecycle()
    var forgetting by remember { mutableStateOf<TrustedHost?>(null) }
    LaunchedEffect(found, auto) { model.connectAutomatically(found) }

    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(20.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Image(painterResource(R.drawable.ic_logo), contentDescription = null, Modifier.size(44.dp))
            Column(Modifier.padding(start = 12.dp)) {
                Text("DEXILE", style = MaterialTheme.typography.headlineSmall, fontWeight = FontWeight.Bold)
                Note("Control your computer from here")
            }
        }

        NetworkDropdown(onWifi, found, trusted, model::connect) { forgetting = it }

        Button(onScan, Modifier.fillMaxWidth().heightIn(min = 56.dp)) {
            Glyph(R.drawable.ic_scan)
            Text("Scan QR code", Modifier.padding(start = 10.dp), style = MaterialTheme.typography.titleMedium)
        }

        val away = trusted.filter { host -> found.none(host::matches) }
        if (away.isNotEmpty()) {
            Panel {
                Heading("Not on this network")
                for (host in away) {
                    HostRow(host.name, "Last seen at ${host.address}", "Try", { model.connect(host) }) {
                        forgetting = host
                    }
                }
            }
        }

        Panel {
            Row(
                Modifier
                    .fillMaxWidth()
                    .heightIn(min = 48.dp)
                    .toggleable(auto, role = Role.Switch, onValueChange = model::setAutoConnect),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(Modifier.weight(1f).padding(end = 12.dp)) {
                    Text("Connect automatically", fontWeight = FontWeight.SemiBold)
                    Note("Joins a paired computer as soon as it appears")
                }
                Switch(auto, onCheckedChange = null)
            }
            HorizontalDivider()
            AddressForm(model::connectManually)
        }
    }

    forgetting?.let { host ->
        AlertDialog(
            onDismissRequest = { forgetting = null },
            title = { Text("Forget ${host.name}?") },
            text = { Text("You will need to pair again. Remove this phone in DEXILE on the computer as well.") },
            confirmButton = {
                TextButton({
                    model.forget(host)
                    forgetting = null
                }) { Text("Forget") }
            },
            dismissButton = { TextButton({ forgetting = null }) { Text("Keep") } },
        )
    }
}

/** Opens by itself when a computer appears. The user can still close it. */
@Composable
private fun NetworkDropdown(
    onWifi: Boolean,
    found: List<FoundHost>,
    trusted: List<TrustedHost>,
    onConnect: (FoundHost) -> Unit,
    onForget: (TrustedHost) -> Unit,
) {
    var open by rememberSaveable { mutableStateOf(false) }
    LaunchedEffect(found.isEmpty()) { open = found.isNotEmpty() }
    val turn by animateFloatAsState(if (open) 180f else 0f, label = "chevron")

    Panel {
        Row(
            Modifier
                .fillMaxWidth()
                .heightIn(min = 48.dp)
                .clip(MaterialTheme.shapes.small)
                .clickable(enabled = found.isNotEmpty()) { open = !open }
                .semantics { stateDescription = if (open) "Expanded" else "Collapsed" },
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Badge(R.drawable.ic_wifi)
            Column(Modifier.weight(1f).padding(horizontal = 14.dp)) {
                Text(
                    when (found.size) {
                        0 -> if (onWifi) "Looking for computers…" else "Not on Wi-Fi"
                        1 -> "1 computer on this network"
                        else -> "${found.size} computers on this network"
                    },
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.SemiBold,
                )
                if (found.isEmpty()) {
                    Note(
                        if (onWifi) {
                            "Open DEXILE on your computer, on this same network."
                        } else {
                            "Join the same Wi-Fi as your computer, or share this phone's hotspot with it."
                        },
                    )
                }
            }
            if (found.isNotEmpty()) Glyph(R.drawable.ic_chevron, Modifier.rotate(turn))
        }
        if (found.isEmpty() && onWifi) LinearProgressIndicator(Modifier.fillMaxWidth())
        AnimatedVisibility(open && found.isNotEmpty()) {
            Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                for (host in found) {
                    val known = trusted.firstOrNull { it.matches(host) }
                    val detail =
                        when {
                            known != null -> "Paired"
                            host.open -> "Open to connect"
                            else -> "New. Needs a pairing code"
                        }
                    val action = if (known != null || host.open) "Connect" else "Pair"
                    HostRow(host.name, detail, action, { onConnect(host) }, known?.let { { onForget(it) } })
                }
            }
        }
    }
}

@Composable
private fun HostRow(
    name: String,
    detail: String,
    action: String,
    onAction: () -> Unit,
    onForget: (() -> Unit)?,
) {
    var menu by remember { mutableStateOf(false) }
    Row(verticalAlignment = Alignment.CenterVertically) {
        Badge(R.drawable.ic_pc)
        Column(Modifier.weight(1f).padding(horizontal = 14.dp)) {
            Text(name, style = MaterialTheme.typography.titleMedium)
            Note(detail)
        }
        FilledTonalButton(onAction) { Text(action) }
        if (onForget != null) {
            Box {
                IconButton({ menu = true }) { Icon(painterResource(R.drawable.ic_more), "More options for $name") }
                DropdownMenu(menu, onDismissRequest = { menu = false }) {
                    DropdownMenuItem({ Text("Forget") }, onClick = {
                        menu = false
                        onForget()
                    })
                }
            }
        }
    }
}

@Composable
private fun AddressForm(onConnect: (address: String, port: String) -> Unit) {
    var shown by rememberSaveable { mutableStateOf(false) }
    var address by rememberSaveable { mutableStateOf("") }
    var port by rememberSaveable { mutableStateOf("47823") }
    if (!shown) {
        TextButton({ shown = true }, Modifier.fillMaxWidth()) { Text("Enter an address instead") }
        return
    }
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        OutlinedTextField(
            address,
            { address = it },
            Modifier.weight(1f),
            label = { Text("IP address") },
            singleLine = true,
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal),
        )
        OutlinedTextField(
            port,
            { port = it },
            Modifier.width(104.dp),
            label = { Text("Port") },
            singleLine = true,
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
        )
    }
    FilledTonalButton({ onConnect(address, port) }, Modifier.fillMaxWidth()) { Text("Connect to address") }
}
