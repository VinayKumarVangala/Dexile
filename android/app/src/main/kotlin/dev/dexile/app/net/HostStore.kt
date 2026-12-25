package dev.dexile.app.net

import android.content.Context
import androidx.core.content.edit
import dev.dexile.protocol.Bytes32
import dev.dexile.protocol.OpaqueId
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

/** A paired computer. None of this is secret; the signing key is in Android Keystore. */
@Serializable
data class TrustedHost(
    val fingerprint: Bytes32,
    val deviceId: OpaqueId,
    val name: String,
    val address: String,
    val port: Int,
) {
    val endpoint get() = Endpoint(address, port)

    fun matches(found: FoundHost) = found.idHint.isNotEmpty() && fingerprint.value.startsWith(found.idHint)
}

@Serializable
data class TouchpadSettings(
    val pointerSpeed: Float = 1.5f,
    val scrollSpeed: Float = 1f,
    /** How far a finger may move, in dp, and still count as a tap. */
    val tapDistance: Float = 8f,
)

class HostStore(
    context: Context,
) {
    private val preferences = context.getSharedPreferences("dexile", Context.MODE_PRIVATE)
    private val json = Json { ignoreUnknownKeys = true }

    var hosts: List<TrustedHost>
        get() = read("hosts") ?: emptyList()
        set(value) = preferences.edit { putString("hosts", json.encodeToString(value)) }

    var touchpad: TouchpadSettings
        get() = read("touchpad") ?: TouchpadSettings()
        set(value) = preferences.edit { putString("touchpad", json.encodeToString(value)) }

    var autoConnect: Boolean
        get() = preferences.getBoolean("auto_connect", true)
        set(value) = preferences.edit { putBoolean("auto_connect", value) }

    var liveTyping: Boolean
        get() = preferences.getBoolean("live_typing", true)
        set(value) = preferences.edit { putBoolean("live_typing", value) }

    private inline fun <reified T> read(name: String): T? =
        preferences.getString(name, null)?.let { text ->
            try {
                json.decodeFromString<T>(text)
            } catch (_: IllegalArgumentException) {
                null
            }
        }
}
