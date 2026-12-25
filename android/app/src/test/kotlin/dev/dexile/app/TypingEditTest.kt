package dev.dexile.app

import kotlin.test.Test
import kotlin.test.assertEquals

class TypingEditTest {
    @Test
    fun `sends only what changed`() {
        assertEquals(TypingEdit(0, "a"), TypingEdit.between("", "a"))
        assertEquals(TypingEdit(0, "o"), TypingEdit.between("hell", "hello"))
        assertEquals(TypingEdit(1, ""), TypingEdit.between("hello", "hell"))
        assertEquals(TypingEdit(2, "he "), TypingEdit.between("teh", "the "))
        assertEquals(TypingEdit(3, ""), TypingEdit.between("abc", ""))
        assertEquals(TypingEdit(0, ""), TypingEdit.between("same", "same"))
        assertEquals(TypingEdit(2, "Xc"), TypingEdit.between("abc", "aXc"))
    }

    @Test
    fun `keeps emoji and other scripts whole`() {
        assertEquals(TypingEdit(1, "😁"), TypingEdit.between("a😀", "a😁"))
        assertEquals(TypingEdit(1, ""), TypingEdit.between("नम", "न"))
    }
}
