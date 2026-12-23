package dev.dexile.protocol

import java.net.URI

/** The content of the QR code on the host's pairing screen. */
data class PairingLink(
    val addresses: List<String>,
    val port: Int,
    val fingerprint: Bytes32,
    val token: Bytes32,
) {
    companion object {
        /** Returns null for any other QR code. */
        fun parse(text: String): PairingLink? =
            try {
                val uri = URI(text)
                require(uri.scheme == "dexile" && uri.authority == "pair" && uri.path.isEmpty())
                val values = uri.query.split('&').map { it.substringBefore('=') to it.substringAfter('=') }
                val single = { name: String -> values.single { it.first == name }.second }
                val addresses = values.filter { it.first == "h" }.map { it.second }
                require(single("v") == "$PROTOCOL_VERSION")
                require(addresses.size in 1..4 && addresses.all(::isLocalAddress))
                val port = single("p").toInt()
                require(port in 1..65_535)
                PairingLink(addresses, port, Bytes32(single("f")), Bytes32(single("t")))
            } catch (_: Exception) {
                null
            }
    }
}

/** Whether this is an IPv4 address that can only be on a local network. */
fun isLocalAddress(text: String): Boolean {
    val parts = text.split('.').map { part -> part.takeIf { it.length in 1..3 }?.toIntOrNull() ?: return false }
    if (parts.size != 4 || parts.any { it !in 0..255 }) return false
    val (a, b) = parts
    return a == 10 || a == 127 || (a == 172 && b in 16..31) || (a == 192 && b == 168) || (a == 169 && b == 254)
}
