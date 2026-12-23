package dev.dexile.protocol

import java.security.MessageDigest
import java.security.SecureRandom
import java.util.Base64
import javax.crypto.Mac
import javax.crypto.spec.SecretKeySpec

// The constructions defined in docs/architecture/protocol.md.

private val encoder = Base64.getUrlEncoder().withoutPadding()
private val decoder = Base64.getUrlDecoder()

fun ByteArray.toBase64Url(): String = encoder.encodeToString(this)

fun String.fromBase64Url(): ByteArray = decoder.decode(this)

fun Bytes32.bytes(): ByteArray = value.fromBase64Url()

fun randomBytes32() = Bytes32(ByteArray(32).also { SecureRandom().nextBytes(it) }.toBase64Url())

private fun label(text: String) = "$text\u0000".toByteArray(Charsets.US_ASCII)

private fun sha256(vararg parts: ByteArray): ByteArray =
    MessageDigest.getInstance("SHA-256").apply { parts.forEach(::update) }.digest()

/** The identity of a host: the hash of the public key in its certificate. */
fun hostFingerprint(subjectPublicKeyInfo: ByteArray) = Bytes32(sha256(subjectPublicKeyInfo).toBase64Url())

/** Ties signatures to one host and one connection. */
class Binding(
    private val host: Bytes32,
    private val challenge: Bytes32,
) {
    private fun message(
        name: String,
        subject: ByteArray,
    ) = label(name) + host.bytes() + challenge.bytes() + subject

    fun pairingMessage(key: PublicKey) = message("dexile-pair-v1", key.value.fromBase64Url())

    fun sessionMessage(device: OpaqueId) = message("dexile-session-v1", device.value.fromBase64Url())

    fun tokenProof(
        token: Bytes32,
        key: PublicKey,
    ): Bytes32 {
        val mac = Mac.getInstance("HmacSHA256")
        mac.init(SecretKeySpec(token.bytes(), "HmacSHA256"))
        return Bytes32(mac.doFinal(message("dexile-token-v1", key.value.fromBase64Url())).toBase64Url())
    }
}

fun commitmentMatches(
    commitment: Bytes32,
    host: Bytes32,
    key: PublicKey,
    hostNonce: Bytes32,
): Boolean {
    val expected = sha256(label("dexile-commit-v1"), host.bytes(), key.value.fromBase64Url(), hostNonce.bytes())
    return MessageDigest.isEqual(expected, commitment.bytes())
}

/** The six digits that the user compares on both screens. */
fun confirmationCode(
    host: Bytes32,
    key: PublicKey,
    clientNonce: Bytes32,
    hostNonce: Bytes32,
): String {
    val hash =
        sha256(
            label("dexile-code-v1"),
            host.bytes(),
            key.value.fromBase64Url(),
            clientNonce.bytes(),
            hostNonce.bytes(),
        )
    val number = hash.take(4).fold(0L) { total, byte -> (total shl 8) or (byte.toLong() and 0xff) }
    return (number % 1_000_000).toString().padStart(6, '0')
}

/** Converts the DER signature that Android creates to the raw form in the protocol. */
fun signatureFromDer(der: ByteArray): Signature {
    var position = 0

    fun next() = der[position++].toInt() and 0xff

    fun number(): ByteArray {
        require(next() == 0x02) { "Invalid signature" }
        val length = next()
        val value = der.copyOfRange(position, position + length).dropWhile { it == 0.toByte() }
        position += length
        require(value.size <= 32) { "Invalid signature" }
        return ByteArray(32 - value.size) + value
    }
    require(next() == 0x30 && next() == der.size - 2) { "Invalid signature" }
    return Signature((number() + number()).toBase64Url())
}
