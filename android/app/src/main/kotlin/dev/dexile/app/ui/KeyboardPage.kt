package dev.dexile.app.ui

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.isImeVisible
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.dexile.app.MainViewModel
import dev.dexile.protocol.CapabilityFlags
import dev.dexile.protocol.Modifier as KeyModifier

private class KeyButton(
    val label: String,
    val key: String,
    val modifiers: List<KeyModifier> = emptyList(),
    val description: String = label,
)

private val keys =
    listOf(
        KeyButton("Enter", "enter"),
        KeyButton("Backspace", "backspace"),
        KeyButton("Tab", "tab"),
        KeyButton("Esc", "escape", description = "Escape"),
        KeyButton("Delete", "delete"),
        KeyButton("←", "arrow_left", description = "Left arrow"),
        KeyButton("↑", "arrow_up", description = "Up arrow"),
        KeyButton("↓", "arrow_down", description = "Down arrow"),
        KeyButton("→", "arrow_right", description = "Right arrow"),
        KeyButton("Home", "home"),
        KeyButton("End", "end"),
        KeyButton("Page up", "page_up"),
        KeyButton("Page down", "page_down"),
    )

private val modifierNames =
    listOf(
        KeyModifier.Ctrl to "Ctrl",
        KeyModifier.Alt to "Alt",
        KeyModifier.Shift to "Shift",
        KeyModifier.Meta to "Win",
    )

private val shortcuts =
    listOf(
        KeyButton("Copy", "c", listOf(KeyModifier.Ctrl)),
        KeyButton("Paste", "v", listOf(KeyModifier.Ctrl)),
        KeyButton("Cut", "x", listOf(KeyModifier.Ctrl)),
        KeyButton("Select all", "a", listOf(KeyModifier.Ctrl)),
        KeyButton("Undo", "z", listOf(KeyModifier.Ctrl)),
        KeyButton("Redo", "y", listOf(KeyModifier.Ctrl)),
        KeyButton("Save", "s", listOf(KeyModifier.Ctrl)),
        KeyButton("Find", "f", listOf(KeyModifier.Ctrl)),
        KeyButton("Switch window", "tab", listOf(KeyModifier.Alt)),
        KeyButton("Close window", "f4", listOf(KeyModifier.Alt)),
        KeyButton("Show desktop", "d", listOf(KeyModifier.Meta)),
        KeyButton("Task Manager", "escape", listOf(KeyModifier.Ctrl, KeyModifier.Shift)),
    )

private val presentation =
    listOf(
        KeyButton("Previous slide", "page_up"),
        KeyButton("Next slide", "page_down"),
        KeyButton("Start slideshow", "f5"),
        KeyButton("Blank screen", "b"),
        KeyButton("End slideshow", "escape"),
    )

private val media =
    listOf(
        KeyButton("Previous", "media_previous", description = "Previous track"),
        KeyButton("Play or pause", "media_play_pause"),
        KeyButton("Next", "media_next", description = "Next track"),
        KeyButton("Volume down", "volume_down"),
        KeyButton("Mute", "volume_mute"),
        KeyButton("Volume up", "volume_up"),
    )

private enum class KeySet(
    val title: String,
    val buttons: List<KeyButton>,
) {
    Keys("Keys", keys),
    Shortcuts("Shortcuts", shortcuts),
    Slides("Presentation", presentation),
    Media("Media", media),
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun KeyboardPage(
    model: MainViewModel,
    flags: CapabilityFlags,
) {
    val live by model.liveTyping.collectAsStateWithLifecycle()
    var text by rememberSaveable { mutableStateOf("") }
    var held by remember { mutableStateOf(emptySet<KeyModifier>()) }
    var set by rememberSaveable { mutableStateOf(KeySet.Keys) }
    val softKeyboard = LocalSoftwareKeyboardController.current

    Column(
        Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        OutlinedTextField(
            if (live) model.line else text,
            { if (live) model.typeLive(it) else text = it },
            Modifier.fillMaxWidth().onPreviewKeyEvent {
                // There is nothing to delete here, but there may be on the computer.
                val passOn = live && model.line.isEmpty() && it.key == Key.Backspace
                if (passOn && it.type == KeyEventType.KeyDown) model.key("backspace")
                passOn
            },
            enabled = flags.inputText,
            label = { Text(if (live) "Type here" else "Text for the computer") },
            supportingText = {
                Text(if (live) "It appears on the computer as you type." else "It goes where the computer's cursor is.")
            },
            maxLines = 5,
        )
        Row(
            Modifier
                .fillMaxWidth()
                .heightIn(min = 48.dp)
                .toggleable(live, role = Role.Switch, onValueChange = model::setLiveTyping),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text("Type live", Modifier.weight(1f))
            Switch(live, onCheckedChange = null)
        }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            if (!live) {
                Button(
                    { model.type(text) { text = "" } },
                    Modifier.weight(1f).heightIn(min = 48.dp),
                    enabled = text.isNotEmpty() && flags.inputText,
                ) { Text("Send text") }
            }
            if (WindowInsets.isImeVisible) {
                OutlinedButton({ softKeyboard?.hide() }, Modifier.heightIn(min = 48.dp)) { Text("Hide keyboard") }
            }
        }

        Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            for (item in KeySet.entries) {
                FilterChip(item == set, {
                    set = item
                    held = emptySet()
                }, { Text(item.title) })
            }
        }
        Panel {
            if (set == KeySet.Keys) {
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    for ((modifier, name) in modifierNames) {
                        FilterChip(
                            modifier in held,
                            { held = if (modifier in held) held - modifier else held + modifier },
                            { Text(name) },
                        )
                    }
                }
                Note("A selected modifier applies to the next key.")
            }
            val enabled =
                when (set) {
                    KeySet.Keys, KeySet.Shortcuts -> flags.inputSpecialKeys
                    KeySet.Slides -> flags.presentationControls
                    KeySet.Media -> flags.mediaControls
                }
            Keys(set.buttons, enabled) {
                model.key(it.key, (it.modifiers + held).distinct())
                held = emptySet()
            }
        }
        Text(
            "Windows blocks remote input in apps that run as administrator, on the sign-in screen and in some " +
                "password fields and games.",
            style = MaterialTheme.typography.bodySmall,
        )
    }
}

@Composable
private fun Keys(
    buttons: List<KeyButton>,
    enabled: Boolean,
    onPress: (KeyButton) -> Unit,
) {
    FlowRow(
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        for (button in buttons) {
            FilledTonalButton(
                { onPress(button) },
                Modifier.heightIn(min = 52.dp).semantics { contentDescription = button.description },
                enabled = enabled,
            ) { Text(button.label) }
        }
    }
}
