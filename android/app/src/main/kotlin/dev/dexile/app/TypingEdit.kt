package dev.dexile.app

/** What turns one text into another at its end: characters to delete, then text to add. */
data class TypingEdit(
    val backspaces: Int,
    val text: String,
) {
    companion object {
        fun between(
            old: String,
            new: String,
        ): TypingEdit {
            var same = old.commonPrefixWith(new).length
            // Never split a character that uses two units, such as an emoji.
            if (same > 0 && old[same - 1].isHighSurrogate()) same--
            return TypingEdit(old.codePointCount(same, old.length), new.substring(same))
        }
    }
}
