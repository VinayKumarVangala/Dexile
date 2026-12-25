package dev.dexile.app.ui

import androidx.annotation.DrawableRes
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import dev.dexile.app.R

private val light =
    lightColorScheme(
        primary = Color(0xFF007A63),
        onPrimary = Color.White,
        primaryContainer = Color(0xFFC4F2E5),
        onPrimaryContainer = Color(0xFF00382C),
        secondary = Color(0xFF007A63),
        secondaryContainer = Color(0xFFE0E8F0),
        onSecondaryContainer = Color(0xFF0E1A2B),
        background = Color(0xFFEEF2F6),
        onBackground = Color(0xFF0E1A2B),
        surface = Color(0xFFEEF2F6),
        onSurface = Color(0xFF0E1A2B),
        surfaceVariant = Color(0xFFE0E8F0),
        onSurfaceVariant = Color(0xFF506176),
        surfaceContainerLow = Color.White,
        surfaceContainer = Color(0xFFE3E9F0),
        surfaceContainerHigh = Color.White,
        surfaceContainerHighest = Color(0xFFD9E2EB),
        outline = Color(0xFF7C8DA1),
        outlineVariant = Color(0xFFD0DAE4),
        tertiaryContainer = Color(0xFFFFE7BD),
        onTertiaryContainer = Color(0xFF5C3B00),
    )

private val dark =
    darkColorScheme(
        primary = Color(0xFF3DE0B4),
        onPrimary = Color(0xFF06231C),
        primaryContainer = Color(0xFF0C3A37),
        onPrimaryContainer = Color(0xFFC9F7EA),
        secondary = Color(0xFF3DE0B4),
        secondaryContainer = Color(0xFF1F314C),
        onSecondaryContainer = Color(0xFFEAF1F9),
        background = Color(0xFF0B1320),
        onBackground = Color(0xFFEAF1F9),
        surface = Color(0xFF0B1320),
        onSurface = Color(0xFFEAF1F9),
        surfaceVariant = Color(0xFF1C2C45),
        onSurfaceVariant = Color(0xFF9DB0C6),
        surfaceContainerLow = Color(0xFF142136),
        surfaceContainer = Color(0xFF0E1829),
        surfaceContainerHigh = Color(0xFF182740),
        surfaceContainerHighest = Color(0xFF26395A),
        outline = Color(0xFF5B7291),
        outlineVariant = Color(0xFF24364F),
        tertiaryContainer = Color(0xFF3A2C10),
        onTertiaryContainer = Color(0xFFFFD894),
    )

@Composable
fun DexileTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = if (isSystemInDarkTheme()) dark else light,
        shapes = Shapes(medium = RoundedCornerShape(18.dp), large = RoundedCornerShape(24.dp)),
        content = content,
    )
}

@Composable
internal fun Heading(
    text: String,
    modifier: Modifier = Modifier,
) {
    Text(
        text,
        modifier.semantics { heading() },
        style = MaterialTheme.typography.titleMedium,
        fontWeight = FontWeight.SemiBold,
    )
}

@Composable
internal fun Note(
    text: String,
    modifier: Modifier = Modifier,
) {
    Text(
        text,
        modifier,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
        style = MaterialTheme.typography.bodyMedium,
    )
}

/** An icon next to a label that already describes it. */
@Composable
internal fun Glyph(
    @DrawableRes icon: Int,
    modifier: Modifier = Modifier,
) {
    Icon(painterResource(icon), contentDescription = null, modifier)
}

@Composable
internal fun Panel(
    modifier: Modifier = Modifier,
    content: @Composable ColumnScope.() -> Unit,
) {
    Surface(
        modifier.fillMaxWidth(),
        shape = MaterialTheme.shapes.medium,
        color = MaterialTheme.colorScheme.surfaceContainerLow,
        border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
    ) {
        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp), content = content)
    }
}

@Composable
internal fun Badge(
    @DrawableRes icon: Int,
) {
    Surface(
        shape = RoundedCornerShape(13.dp),
        color = MaterialTheme.colorScheme.surfaceVariant,
        contentColor = MaterialTheme.colorScheme.primary,
    ) {
        Glyph(icon, Modifier.padding(10.dp).size(22.dp))
    }
}

/** The phone and the computer, with signals moving between them. */
@Composable
internal fun LinkArt() {
    val line = MaterialTheme.colorScheme.primary
    val transition = rememberInfiniteTransition(label = "link")
    val phase by transition.animateFloat(
        initialValue = 0f,
        targetValue = 1f,
        animationSpec = infiniteRepeatable(tween(700, easing = LinearEasing)),
        label = "phase",
    )
    Row(verticalAlignment = Alignment.CenterVertically) {
        Node(R.drawable.ic_phone)
        Canvas(Modifier.width(96.dp).height(3.dp)) {
            val dash = 7.dp.toPx()
            val gap = 8.dp.toPx()
            drawLine(
                line,
                Offset(0f, size.height / 2),
                Offset(size.width, size.height / 2),
                strokeWidth = size.height,
                pathEffect = PathEffect.dashPathEffect(floatArrayOf(dash, gap), -phase * (dash + gap)),
            )
        }
        Node(R.drawable.ic_pc)
    }
}

@Composable
private fun Node(
    @DrawableRes icon: Int,
) {
    Surface(
        shape = RoundedCornerShape(20.dp),
        color = MaterialTheme.colorScheme.surfaceContainerLow,
        contentColor = MaterialTheme.colorScheme.primary,
        border = BorderStroke(1.5.dp, MaterialTheme.colorScheme.primary),
    ) {
        Box(Modifier.padding(18.dp)) { Glyph(icon, Modifier.size(30.dp)) }
    }
}
