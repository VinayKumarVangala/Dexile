package dev.dexile.protocol

import kotlinx.serialization.KSerializer
import kotlinx.serialization.Serializable
import kotlinx.serialization.descriptors.PrimitiveKind
import kotlinx.serialization.descriptors.PrimitiveSerialDescriptor
import kotlinx.serialization.encoding.Decoder
import kotlinx.serialization.encoding.Encoder
import kotlinx.serialization.json.JsonDecoder
import kotlinx.serialization.json.JsonPrimitive

// Creating one of these values checks it, including when it is read from JSON.
// toString hides anything that may be private.

private fun isBase64Url(
    text: String,
    length: Int,
) = text.length == length && text.all { it in 'A'..'Z' || it in 'a'..'z' || it in '0'..'9' || it == '_' || it == '-' }

private fun String.codePointLength() = codePointCount(0, length)

private fun Char.isAsciiControl() = this < ' ' || this == '\u007f'

private fun isToken(
    text: String,
    extra: String,
) = text.length in 1..64 && text.all { it in 'A'..'Z' || it in 'a'..'z' || it in '0'..'9' || it in extra }

@JvmInline
@Serializable
value class RequestId(
    val value: String,
) {
    init {
        require(isToken(value, "_-")) { "Invalid request identifier" }
    }
}

/** 16 bytes as base64url. */
@JvmInline
@Serializable
value class OpaqueId(
    val value: String,
) {
    init {
        require(isBase64Url(value, 22)) { "Invalid identifier" }
    }
}

/** 32 bytes as base64url: a fingerprint, challenge, nonce, proof or ticket. */
@JvmInline
@Serializable
value class Bytes32(
    val value: String,
) {
    init {
        require(isBase64Url(value, 43)) { "Invalid 32-byte value" }
    }

    override fun toString() = "<32 bytes>"
}

/** An uncompressed P-256 point as base64url. */
@JvmInline
@Serializable
value class PublicKey(
    val value: String,
) {
    init {
        require(isBase64Url(value, 87)) { "Invalid public key" }
    }
}

/** A raw 64-byte ECDSA signature as base64url. */
@JvmInline
@Serializable
value class Signature(
    val value: String,
) {
    init {
        require(isBase64Url(value, 86)) { "Invalid signature" }
    }

    override fun toString() = "<signature>"
}

@JvmInline
@Serializable
value class DisplayName(
    val value: String,
) {
    init {
        require(value.codePointLength() in 1..64 && value.none { it.isAsciiControl() }) { "Invalid name" }
    }
}

@JvmInline
@Serializable
value class VersionString(
    val value: String,
) {
    init {
        require(isToken(value, ".+-")) { "Invalid version" }
    }
}

/** A single file name, never a path. */
@JvmInline
@Serializable
value class FileName(
    val value: String,
) {
    init {
        require(
            value.codePointLength() in 1..255 && value != "." && value != ".." &&
                value.none { it.isAsciiControl() || it == '/' || it == '\\' },
        ) { "Invalid file name" }
    }

    override fun toString() = "<file name>"
}

@JvmInline
@Serializable
value class KeyboardText(
    val value: String,
) {
    init {
        require(
            value.codePointLength() in 1..4096 &&
                value.none { it.isAsciiControl() && it != '\n' && it != '\t' },
        ) { "Invalid text" }
    }

    override fun toString() = "<typed text>"
}

@JvmInline
@Serializable
value class ClipboardText(
    val value: String,
) {
    init {
        require(value.isNotEmpty() && value.encodeToByteArray().size <= MAX_BYTES) { "Invalid clipboard text" }
    }

    override fun toString() = "<clipboard text>"

    companion object {
        const val MAX_BYTES = 262_144
    }
}

/** A key name such as `enter`, `a` or `volume_up`. */
@JvmInline
@Serializable
value class Key(
    val value: String,
) {
    init {
        require(value in names) { "Unknown key" }
    }

    companion object {
        val names: Set<String> =
            buildSet {
                addAll(
                    listOf(
                        "enter",
                        "backspace",
                        "tab",
                        "escape",
                        "delete",
                        "insert",
                        "space",
                        "arrow_up",
                        "arrow_down",
                        "arrow_left",
                        "arrow_right",
                        "home",
                        "end",
                        "page_up",
                        "page_down",
                        "ctrl",
                        "alt",
                        "shift",
                        "meta",
                        "media_play_pause",
                        "media_next",
                        "media_previous",
                        "volume_up",
                        "volume_down",
                        "volume_mute",
                    ),
                )
                (1..12).mapTo(this) { "f$it" }
                ('a'..'z').mapTo(this) { it.toString() }
                ('0'..'9').mapTo(this) { it.toString() }
            }
    }
}

/** A whole number. The default serializer would also accept quoted numbers. */
typealias StrictLong =
    @Serializable(StrictLongSerializer::class)
    Long

internal object StrictLongSerializer : KSerializer<Long> {
    override val descriptor = PrimitiveSerialDescriptor("dev.dexile.StrictLong", PrimitiveKind.LONG)

    override fun serialize(
        encoder: Encoder,
        value: Long,
    ) = encoder.encodeLong(value)

    override fun deserialize(decoder: Decoder): Long {
        val element = (decoder as JsonDecoder).decodeJsonElement()
        require(element is JsonPrimitive && !element.isString) { "Expected a number" }
        return requireNotNull(element.content.toLongOrNull()) { "Expected a whole number" }
    }
}

/** True or false. The default serializer would also accept quoted values. */
typealias StrictBoolean =
    @Serializable(StrictBooleanSerializer::class)
    Boolean

internal object StrictBooleanSerializer : KSerializer<Boolean> {
    override val descriptor = PrimitiveSerialDescriptor("dev.dexile.StrictBoolean", PrimitiveKind.BOOLEAN)

    override fun serialize(
        encoder: Encoder,
        value: Boolean,
    ) = encoder.encodeBoolean(value)

    override fun deserialize(decoder: Decoder): Boolean {
        val element = (decoder as JsonDecoder).decodeJsonElement()
        require(element is JsonPrimitive && !element.isString) { "Expected true or false" }
        return requireNotNull(element.content.toBooleanStrictOrNull()) { "Expected true or false" }
    }
}
