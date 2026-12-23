package dev.dexile.app

import dev.dexile.protocol.PointerButton
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class TouchpadGesturesTest {
    private val gestures = TouchpadGestures(pointerSpeed = 1f, scrollSpeed = 1f, tapDistance = 8f)

    /** Puts down several fingers, one shortly after another. */
    private fun touch(
        fingers: Int,
        time: Long,
    ) = (1..fingers).flatMap { gestures.down(it, time + it) }

    private fun tap(
        fingers: Int,
        time: Long,
    ) = touch(fingers, time) + (fingers - 1 downTo 0).flatMap { gestures.up(it, time + 100) }

    @Test
    fun `one finger tap presses at once and releases later`() {
        assertEquals(listOf<Gesture>(Gesture.Press), tap(1, 0))
        assertTrue(gestures.waiting)
        assertEquals(listOf<Gesture>(Gesture.Release), gestures.expire())
        assertFalse(gestures.waiting)
        assertEquals(emptyList(), gestures.expire())
    }

    @Test
    fun `small movement is sent early and can still be a tap`() {
        gestures.down(1, 0)
        assertEquals(emptyList(), gestures.move(1f, 0f))
        assertEquals(listOf<Gesture>(Gesture.Move(3, 0)), gestures.move(2f, 0f))
        assertEquals(listOf<Gesture>(Gesture.Press), gestures.up(0, 100))
        gestures.expire()
        gestures.down(1, 1000)
        gestures.move(9f, 0f)
        assertEquals(emptyList(), gestures.up(0, 1100))
    }

    @Test
    fun `double tap clicks twice`() {
        val all = tap(1, 0) + tap(1, 200) + gestures.expire()
        assertEquals(listOf(Gesture.Press, Gesture.Release, Gesture.Press, Gesture.Release), all)
    }

    @Test
    fun `tap then hold and move drags until the finger lifts`() {
        assertEquals(listOf<Gesture>(Gesture.Press), tap(1, 0))
        assertEquals(emptyList(), gestures.down(1, 200))
        // The timer may fire late. It must not end a drag.
        assertEquals(emptyList(), gestures.expire())
        assertEquals(listOf<Gesture>(Gesture.Move(30, 0)), gestures.move(20f, 0f))
        assertEquals(listOf<Gesture>(Gesture.Release), gestures.up(0, 900))
        assertFalse(gestures.waiting)
    }

    @Test
    fun `a second finger ends a drag`() {
        tap(1, 0)
        gestures.down(1, 200)
        assertEquals(listOf<Gesture>(Gesture.Release), gestures.down(2, 250))
    }

    @Test
    fun `cancelling lets go of everything`() {
        tap(1, 0)
        gestures.down(1, 200)
        gestures.move(20f, 0f)
        assertEquals(listOf<Gesture>(Gesture.Release), gestures.cancel())
        touch(3, 1000)
        gestures.move(50f, 0f)
        assertEquals(listOf<Gesture>(Gesture.SwitchEnd), gestures.cancel())
        assertEquals(emptyList(), gestures.cancel())
    }

    @Test
    fun `taps with more fingers`() {
        assertEquals(listOf<Gesture>(Gesture.Click(PointerButton.Right)), tap(2, 0))
        assertEquals(listOf<Gesture>(Gesture.Click(PointerButton.Middle)), tap(3, 1000))
        assertEquals(listOf<Gesture>(Gesture.FourFingerTap), tap(4, 2000))
        assertEquals(emptyList(), tap(5, 3000))
    }

    @Test
    fun `long press and movement are not taps`() {
        gestures.down(1, 0)
        assertEquals(emptyList(), gestures.up(0, 400))
        gestures.down(1, 1000)
        assertEquals(listOf<Gesture>(Gesture.Move(30, 0)), gestures.move(20f, 0f))
        assertEquals(emptyList(), gestures.up(0, 1050))
    }

    @Test
    fun `slow movement is not lost`() {
        gestures.down(1, 0)
        gestures.move(10f, 0f)
        val total = (1..10).flatMap { gestures.move(0.4f, 0f) }.sumOf { (it as Gesture.Move).dx }
        assertEquals(6, total)
    }

    @Test
    fun `two fingers scroll and lifting one does not move the pointer`() {
        touch(2, 0)
        assertEquals(listOf<Gesture>(Gesture.Scroll(0, 60)), gestures.move(0f, 20f))
        assertEquals(emptyList(), gestures.up(1, 200))
        assertEquals(emptyList(), gestures.move(30f, 30f))
        assertEquals(emptyList(), gestures.up(0, 300))
    }

    @Test
    fun `three and four finger swipes act once`() {
        for (fingers in 3..4) {
            for ((x, y, direction) in listOf(Triple(3f, -50f, Direction.Up), Triple(0f, 50f, Direction.Down))) {
                touch(fingers, 0)
                assertEquals(listOf<Gesture>(Gesture.Swipe(fingers, direction)), gestures.move(x, y))
                assertEquals(emptyList(), gestures.move(x, y))
                assertEquals(emptyList(), (fingers - 1 downTo 0).flatMap { gestures.up(it, 500) })
            }
        }
        touch(4, 0)
        assertEquals(listOf<Gesture>(Gesture.Swipe(4, Direction.Left)), gestures.move(-50f, 0f))
    }

    @Test
    fun `three fingers sideways move through windows until they lift`() {
        touch(3, 0)
        assertEquals(listOf<Gesture>(Gesture.SwitchWindow(true)), gestures.move(45f, 0f))
        assertEquals(emptyList(), gestures.move(20f, 0f))
        assertEquals(listOf<Gesture>(Gesture.SwitchWindow(true)), gestures.move(40f, 0f))
        assertEquals(listOf<Gesture>(Gesture.SwitchWindow(false)), gestures.move(-60f, 0f))
        assertEquals(emptyList(), gestures.up(2, 700))
        assertEquals(listOf<Gesture>(Gesture.SwitchEnd), gestures.up(1, 710) + gestures.up(0, 720))
    }
}
