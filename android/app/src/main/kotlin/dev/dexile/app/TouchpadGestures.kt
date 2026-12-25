package dev.dexile.app

import dev.dexile.protocol.PointerButton
import kotlin.math.abs
import kotlin.math.hypot

enum class Direction { Up, Down, Left, Right }

/** What a touch means. */
sealed interface Gesture {
    data class Move(
        val dx: Int,
        val dy: Int,
    ) : Gesture

    data class Scroll(
        val dx: Int,
        val dy: Int,
    ) : Gesture

    data class Click(
        val button: PointerButton,
    ) : Gesture

    /** The left button goes down, for a tap or a drag. A [Release] always follows. */
    data object Press : Gesture

    data object Release : Gesture

    data class Swipe(
        val fingers: Int,
        val direction: Direction,
    ) : Gesture

    data object FourFingerTap : Gesture

    /** Moves through open windows until [SwitchEnd]. */
    data class SwitchWindow(
        val forward: Boolean,
    ) : Gesture

    data object SwitchEnd : Gesture
}

/**
 * Turns finger positions into gestures. Distances are in dp. It has no Android types so that it can be tested alone.
 *
 * A tap presses the button at once and releases it in [expire]. A finger that returns before then drags instead.
 */
class TouchpadGestures(
    private val pointerSpeed: Float,
    private val scrollSpeed: Float,
    private val tapDistance: Float,
) {
    private var startedAt = 0L
    private var mostFingers = 0
    private var fingers = 0
    private var travelled = 0f
    private var moving = false
    private var pressed = false
    private var switching = false
    private var swiped = false

    // Movement since the last step of a swipe.
    private var swipeX = 0f
    private var swipeY = 0f

    // Parts of a unit that were not sent yet, so that slow movement is not lost.
    private var restX = 0f
    private var restY = 0f

    /** Whether [expire] must be called after [TAP_AGAIN_MILLIS]. */
    val waiting get() = pressed && fingers == 0

    fun down(
        fingerCount: Int,
        timeMillis: Long,
    ): List<Gesture> {
        if (mostFingers == 0) {
            startedAt = timeMillis
            travelled = 0f
            moving = false
            swiped = false
        }
        mostFingers = maxOf(mostFingers, fingerCount)
        fingers = fingerCount
        restX = 0f
        restY = 0f
        swipeX = 0f
        swipeY = 0f
        // Only one finger drags.
        return if (fingerCount > 1) release() else emptyList()
    }

    /** [dx] and [dy] are the average movement of all fingers since the last call. */
    fun move(
        dx: Float,
        dy: Float,
    ): List<Gesture> {
        travelled += hypot(dx, dy)
        // One finger moves the pointer almost at once, so that small and slow movement does not stick.
        val still = if (mostFingers == 1) minOf(STILL_DISTANCE, tapDistance) else tapDistance
        if (!moving && travelled <= still) return emptyList()
        moving = true
        // After several fingers, lifting some of them first must not start another gesture.
        if (fingers != mostFingers) return emptyList()
        return when (fingers) {
            1 -> {
                val (x, y) = steps(dx, dy, pointerSpeed * PIXELS_PER_DP, MOVE_LIMIT) ?: return emptyList()
                listOf(Gesture.Move(x, y))
            }

            2 -> {
                // Content follows the fingers, as on a phone. Wheel units point the other way sideways.
                val (x, y) = steps(dx, dy, scrollSpeed * SCROLL_UNITS_PER_DP, SCROLL_LIMIT) ?: return emptyList()
                listOf(Gesture.Scroll(-x, y))
            }

            3, 4 -> {
                swipe(dx, dy)
            }

            else -> {
                emptyList()
            }
        }
    }

    private fun swipe(
        dx: Float,
        dy: Float,
    ): List<Gesture> {
        swipeX += dx
        swipeY += dy
        if (switching) {
            if (abs(swipeX) < SWITCH_STEP) return emptyList()
            val forward = swipeX > 0
            swipeX = 0f
            return listOf(Gesture.SwitchWindow(forward))
        }
        if (swiped || maxOf(abs(swipeX), abs(swipeY)) < SWIPE_DISTANCE) return emptyList()
        swiped = true
        val direction =
            when {
                abs(swipeX) > abs(swipeY) -> if (swipeX > 0) Direction.Right else Direction.Left
                swipeY > 0 -> Direction.Down
                else -> Direction.Up
            }
        val sideways = direction == Direction.Left || direction == Direction.Right
        if (fingers == 3 && sideways) {
            switching = true
            swipeX = 0f
            return listOf(Gesture.SwitchWindow(direction == Direction.Right))
        }
        return listOf(Gesture.Swipe(fingers, direction))
    }

    /** Call when a finger lifts. */
    fun up(
        remainingFingers: Int,
        timeMillis: Long,
    ): List<Gesture> {
        fingers = remainingFingers
        if (remainingFingers > 0) return emptyList()
        val isTap = travelled <= tapDistance && timeMillis - startedAt <= TAP_MILLIS
        val count = mostFingers
        mostFingers = 0
        val ended = release() + endSwitch()
        if (!isTap) return ended
        return ended +
            when (count) {
                1 -> {
                    pressed = true
                    listOf(Gesture.Press)
                }

                2 -> {
                    listOf(Gesture.Click(PointerButton.Right))
                }

                3 -> {
                    listOf(Gesture.Click(PointerButton.Middle))
                }

                4 -> {
                    listOf(Gesture.FourFingerTap)
                }

                else -> {
                    emptyList()
                }
            }
    }

    /** Ends a tap that no drag followed. */
    fun expire(): List<Gesture> = if (waiting) release() else emptyList()

    /** Forgets the touch and lets go of everything. */
    fun cancel(): List<Gesture> {
        mostFingers = 0
        fingers = 0
        return release() + endSwitch()
    }

    private fun release(): List<Gesture> {
        if (!pressed) return emptyList()
        pressed = false
        return listOf(Gesture.Release)
    }

    private fun endSwitch(): List<Gesture> {
        if (!switching) return emptyList()
        switching = false
        return listOf(Gesture.SwitchEnd)
    }

    private fun steps(
        dx: Float,
        dy: Float,
        scale: Float,
        limit: Int,
    ): Pair<Int, Int>? {
        restX += dx * scale
        restY += dy * scale
        val x = restX.toInt()
        val y = restY.toInt()
        restX -= x
        restY -= y
        return if (x == 0 && y == 0) null else x.coerceIn(-limit, limit) to y.coerceIn(-limit, limit)
    }

    companion object {
        /** How long after a tap a finger can return to drag. */
        const val TAP_AGAIN_MILLIS = 200L
        private const val TAP_MILLIS = 250L
        private const val STILL_DISTANCE = 1.5f
        private const val PIXELS_PER_DP = 1.5f
        private const val SCROLL_UNITS_PER_DP = 3f
        private const val MOVE_LIMIT = 4_096
        private const val SCROLL_LIMIT = 1_200
        private const val SWIPE_DISTANCE = 40f
        private const val SWITCH_STEP = 56f
    }
}
