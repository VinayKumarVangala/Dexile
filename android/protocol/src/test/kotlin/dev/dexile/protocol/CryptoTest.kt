package dev.dexile.protocol

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import java.io.File
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

class CryptoTest {
    private val file = File(System.getProperty("dexile.protocol"), "examples/v1/crypto-vectors.json")
    private val vectors = Json.parseToJsonElement(file.readText()).jsonObject
    private val expected = vectors.getValue("expected").jsonObject

    private fun input(name: String) = vectors.getValue(name).jsonPrimitive.content

    private fun output(name: String) = expected.getValue(name).jsonPrimitive.content

    @Test
    fun `matches the shared vectors`() {
        val host = Bytes32(input("host_fingerprint"))
        val key = PublicKey(input("device_public_key"))
        val hostNonce = Bytes32(input("host_nonce"))
        val binding = Binding(host, Bytes32(input("challenge")))

        assertEquals(host, hostFingerprint(input("host_spki_der").fromBase64Url()))
        assertEquals(output("pairing_signature_input"), binding.pairingMessage(key).toBase64Url())
        assertEquals(
            output("session_signature_input"),
            binding.sessionMessage(OpaqueId(input("device_id"))).toBase64Url(),
        )
        assertEquals(output("token_proof"), binding.tokenProof(Bytes32(input("pairing_token")), key).value)
        assertTrue(commitmentMatches(Bytes32(output("commitment")), host, key, hostNonce))
        assertFalse(commitmentMatches(hostNonce, host, key, hostNonce))
        val code = confirmationCode(host, key, Bytes32(input("client_nonce")), hostNonce)
        assertEquals(output("confirmation_code"), code)
    }

    @Test
    fun `converts signatures with short and padded numbers`() {
        val der = byteArrayOf(0x30, 0x07, 0x02, 0x02, 0x00, 0x80.toByte(), 0x02, 0x01, 0x05)
        val raw = ByteArray(64)
        raw[31] = 0x80.toByte()
        raw[63] = 5
        assertContentEquals(raw, signatureFromDer(der).value.fromBase64Url())
    }

    @Test
    fun `reads only valid pairing links`() {
        val print = input("host_fingerprint")
        val token = input("pairing_token")
        val good = "dexile://pair?v=1&p=47823&f=$print&t=$token&h=192.168.1.5&h=10.0.0.2"
        val link = assertNotNull(PairingLink.parse(good))
        assertEquals(listOf("192.168.1.5", "10.0.0.2"), link.addresses)
        val bad =
            listOf(
                "https://example.com",
                "hello",
                good.replace("v=1", "v=2"),
                good.replace("p=47823", "p=0"),
                good.replace("192.168.1.5", "8.8.8.8"),
                good.replace("192.168.1.5", "example.com"),
                good.replace("&t=$token", ""),
                "$good&p=1",
            )
        for (text in bad) assertNull(PairingLink.parse(text), text)
    }
}
