package dev.dexile.app.ui

import android.view.HapticFeedbackConstants
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.systemGestureExclusion
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Slider
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.changedToUp
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChange
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import dev.dexile.app.Gesture
import dev.dexile.app.MainViewModel
import dev.dexile.app.R
import dev.dexile.app.TouchpadGestures
import dev.dexile.app.net.TouchpadSettings
import dev.dexile.protocol.ButtonAction
import dev.dexile.protocol.CapabilityFlags
import dev.dexile.protocol.PointerButton
import kotlinx.coroutines.Job
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlin.math.roundToInt

@Composable
fun TouchpadPage(
    model: MainViewModel,
    flags: CapabilityFlags,
) {
    val settings by model.touchpad.collectAsStateWithLifecycle()
    val holding by model.holding.collectAsStateWithLifecycle()
    var adjusting by rememberSaveable { mutableStateOf(false) }

    Column(Modifier.fillMaxSize().padding(horizontal = 14.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Touchpad(settings, model::gesture, Modifier.weight(1f).fillMaxWidth())
        Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            val button = Modifier.weight(1f).heightIn(min = 60.dp)
            FilledTonalButton(
                { model.click(PointerButton.Left) },
                button,
                enabled = flags.inputPointerButtons,
                shape = RoundedCornerShape(18.dp, 6.dp, 6.dp, 18.dp),
            ) { Text("Left") }
            FilledTonalButton(
                { model.click(PointerButton.Right) },
                button,
                enabled = flags.inputPointerButtons,
                shape = RoundedCornerShape(6.dp, 18.dp, 18.dp, 6.dp),
            ) { Text("Right") }
        }
        Row(
            Modifier.padding(bottom = 8.dp),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            val button = Modifier.weight(1f).heightIn(min = 48.dp)
            if (holding) {
                Button({ model.hold(false) }, button) { Text("Release") }
            } else {
                OutlinedButton({ model.hold(true) }, button, enabled = flags.inputPointerButtons) { Text("Hold") }
            }
            OutlinedButton(
                { model.click(PointerButton.Left, ButtonAction.DoubleClick) },
                button,
                enabled = flags.inputPointerButtons,
            ) { Text("Double") }
            FilledTonalIconButton({ model.gesture(Gesture.Scroll(0, 240)) }, enabled = flags.inputScroll) {
                Icon(painterResource(R.drawable.ic_up), "Scroll up")
            }
            FilledTonalIconButton({ model.gesture(Gesture.Scroll(0, -240)) }, enabled = flags.inputScroll) {
                Icon(painterResource(R.drawable.ic_up), "Scroll down", Modifier.rotate(180f))
            }
            FilledTonalIconButton({ adjusting = true }) {
                Icon(painterResource(R.drawable.ic_tune), "Gestures and touchpad settings")
            }
        }
    }
    if (adjusting) TouchpadSheet(settings, model::setTouchpad) { adjusting = false }
}

@Composable
private fun Touchpad(
    settings: TouchpadSettings,
    onGesture: (Gesture) -> Unit,
    modifier: Modifier,
) {
    val view = LocalView.current
    val report by rememberUpdatedState(onGesture)
    var touches by remember { mutableStateOf(emptyList<Offset>()) }
    val hint by animateFloatAsState(if (touches.isEmpty()) 1f else 0f, label = "hint")
    val glow = MaterialTheme.colorScheme.primary
    val dots = MaterialTheme.colorScheme.outlineVariant

    Surface(
        modifier,
        shape = MaterialTheme.shapes.large,
        color = MaterialTheme.colorScheme.surfaceContainerLow,
        border = BorderStroke(1.dp, if (touches.isEmpty()) dots else glow),
    ) {
        Box(contentAlignment = Alignment.Center) {
            // The dots have their own layer, so that a moving finger does not draw them again.
            Canvas(Modifier.fillMaxSize().graphicsLayer()) {
                val step = 26.dp.toPx()
                var y = step
                while (y < size.height - step / 2) {
                    var x = step
                    while (x < size.width - step / 2) {
                        drawCircle(dots, 1.2.dp.toPx(), Offset(x, y))
                        x += step
                    }
                    y += step
                }
            }
            Canvas(
                Modifier
                    .fillMaxSize()
                    .systemGestureExclusion()
                    .semantics { contentDescription = "Touchpad" }
                    .pointerInput(settings) {
                        val gestures =
                            TouchpadGestures(settings.pointerSpeed, settings.scrollSpeed, settings.tapDistance)

                        fun send(all: List<Gesture>) {
                            for (gesture in all) {
                                if (gesture !is Gesture.Move && gesture !is Gesture.Scroll) {
                                    view.performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP)
                                }
                                report(gesture)
                            }
                        }
                        try {
                            coroutineScope {
                                var expiry: Job? = null
                                awaitEachGesture {
                                    val first = awaitFirstDown()
                                    expiry?.cancel()
                                    send(gestures.down(1, first.uptimeMillis))
                                    touches = listOf(first.position)
                                    var fingers = 1
                                    while (fingers > 0) {
                                        val event = awaitPointerEvent()
                                        val time = event.changes.first().uptimeMillis
                                        val pressed = event.changes.filter { it.pressed }
                                        if (pressed.size > fingers) {
                                            send(gestures.down(pressed.size, time))
                                        } else if (pressed.size < fingers || event.changes.any { it.changedToUp() }) {
                                            send(gestures.up(pressed.size, time))
                                        } else {
                                            val total =
                                                pressed.fold(
                                                    Offset.Zero,
                                                ) { sum, it -> sum + it.positionChange() }
                                            val average = total / pressed.size.toFloat() / density
                                            send(gestures.move(average.x, average.y))
                                        }
                                        fingers = pressed.size
                                        touches = pressed.map { it.position }
                                        event.changes.forEach { it.consume() }
                                    }
                                    if (gestures.waiting) {
                                        expiry =
                                            launch {
                                                delay(TouchpadGestures.TAP_AGAIN_MILLIS)
                                                send(gestures.expire())
                                            }
                                    }
                                }
                            }
                        } finally {
                            touches = emptyList()
                            send(gestures.cancel())
                        }
                    },
            ) {
                val radius = 64.dp.toPx()
                for (touch in touches) {
                    val light = Brush.radialGradient(listOf(glow.copy(alpha = 0.55f), Color.Transparent), touch, radius)
                    drawCircle(light, radius, touch)
                }
            }
            Text(
                "Move and tap with one finger\nScroll with two\nSwipe with three or four",
                Modifier.padding(16.dp).alpha(hint),
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                textAlign = TextAlign.Center,
            )
        }
    }
}

private val gestureHelp =
    listOf(
        "Tap" to "Click",
        "Double tap" to "Double-click",
        "Tap, then hold and move" to "Drag and drop",
        "Tap with two fingers" to "Right-click",
        "Move two fingers" to "Scroll",
        "Tap with three fingers" to "Middle-click",
        "Three fingers up" to "Show all windows",
        "Three fingers down" to "Show the desktop",
        "Three fingers sideways" to "Switch window",
        "Tap with four fingers" to "Quick settings",
        "Four fingers up or down" to "Make the window bigger or smaller",
        "Four fingers sideways" to "Switch desktop",
    )

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun TouchpadSheet(
    settings: TouchpadSettings,
    onChange: (TouchpadSettings) -> Unit,
    onClose: () -> Unit,
) {
    ModalBottomSheet(onClose) {
        Column(
            Modifier.verticalScroll(rememberScrollState()).padding(start = 24.dp, end = 24.dp, bottom = 24.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Heading("Feel")
            Setting("Pointer speed", settings.pointerSpeed, 0.5f..4f) { onChange(settings.copy(pointerSpeed = it)) }
            Setting("Scroll speed", settings.scrollSpeed, 0.25f..3f) { onChange(settings.copy(scrollSpeed = it)) }
            Setting("Tap tolerance", settings.tapDistance, 3f..20f) { onChange(settings.copy(tapDistance = it)) }
            TextButton({ onChange(TouchpadSettings()) }) { Text("Reset to defaults") }
            HorizontalDivider()
            Heading("Gestures", Modifier.padding(top = 8.dp))
            for ((touch, result) in gestureHelp) {
                Row(Modifier.fillMaxWidth().padding(vertical = 4.dp), Arrangement.spacedBy(16.dp)) {
                    Text(touch, Modifier.weight(1f), color = MaterialTheme.colorScheme.onSurfaceVariant)
                    Text(result, Modifier.weight(1f), fontWeight = FontWeight.Medium)
                }
            }
        }
    }
}

@Composable
private fun Setting(
    name: String,
    value: Float,
    range: ClosedFloatingPointRange<Float>,
    onChange: (Float) -> Unit,
) {
    Text("$name: ${(value * 10).roundToInt() / 10f}")
    Slider(value, onChange, Modifier.semantics { contentDescription = name }, valueRange = range)
}
