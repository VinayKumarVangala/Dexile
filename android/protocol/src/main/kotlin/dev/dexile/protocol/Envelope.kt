package dev.dexile.protocol

import kotlinx.serialization.KSerializer
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlin.reflect.KClass

const val PROTOCOL_VERSION = 1L

/** Describes the problem without quoting the message, which may be private. */
class ProtocolException(
    message: String,
) : Exception(message)

/** A payload with the identifier that links a request to its replies. */
data class Envelope<out M : Any>(
    val message: M,
    val correlation: RequestId? = null,
)

private enum class Correlation { Required, Optional, None }

private class Entry<M : Any>(
    val type: String,
    val kind: KClass<out M>,
    val serializer: KSerializer<out M>,
    val correlation: Correlation,
)

/** Reads and writes the messages of one side. */
class MessageCodec<M : Any> private constructor(
    private val correlationField: String,
    private val entries: List<Entry<M>>,
) {
    private val byType = entries.associateBy { it.type }

    val types: List<String> get() = entries.map { it.type }

    /** @throws ProtocolException if the message breaks the protocol. */
    fun decode(text: String): Envelope<M> {
        val root = attempt("Message is not valid JSON") { json.parseToJsonElement(text) }
        if (root !is JsonObject || containsNull(root)) throw ProtocolException("Message is not a valid object")
        if (!allowedFields.containsAll(root.keys)) throw ProtocolException("Message has unknown fields")

        val version = root["v"] as? JsonPrimitive
        if (version == null || version.isString || version.content != "$PROTOCOL_VERSION") {
            throw ProtocolException("Protocol version is not supported")
        }
        val type = (root["type"] as? JsonPrimitive)?.takeIf { it.isString }?.content
        val entry = byType[type] ?: throw ProtocolException("Message type is unknown")

        val correlation =
            root[correlationField]?.let { element ->
                attempt("${entry.type} has an invalid identifier") {
                    json.decodeFromJsonElement(RequestId.serializer(), element)
                }
            }
        checkCorrelation(entry, correlation)

        val payload =
            root["payload"] as? JsonObject
                ?: throw ProtocolException("${entry.type} has no payload object")
        val message =
            attempt("${entry.type} has an invalid payload") {
                json.decodeFromJsonElement(entry.serializer, payload)
            }
        return Envelope(message, correlation)
    }

    /** @throws ProtocolException if the identifier is missing or not allowed. */
    fun encode(envelope: Envelope<M>): String {
        val entry = entries.first { it.kind.isInstance(envelope.message) }
        checkCorrelation(entry, envelope.correlation)
        @Suppress("UNCHECKED_CAST")
        val payload = json.encodeToJsonElement(entry.serializer as KSerializer<M>, envelope.message)
        return buildJsonObject {
            put("v", PROTOCOL_VERSION)
            put("type", entry.type)
            envelope.correlation?.let { put(correlationField, it.value) }
            put("payload", payload)
        }.toString()
    }

    private val allowedFields = setOf("v", "type", "payload", correlationField)

    private fun checkCorrelation(
        entry: Entry<M>,
        value: RequestId?,
    ) {
        val valid =
            when (entry.correlation) {
                Correlation.Required -> value != null
                Correlation.Optional -> true
                Correlation.None -> value == null
            }
        if (!valid) throw ProtocolException("${entry.type} has a missing or unexpected identifier")
    }

    companion object {
        private val json = Json { encodeDefaults = false }

        /** The original error can quote private content, so it is not kept. */
        private inline fun <T> attempt(
            problem: String,
            block: () -> T,
        ): T =
            try {
                block()
            } catch (_: IllegalArgumentException) {
                throw ProtocolException(problem)
            }

        private fun containsNull(element: JsonElement): Boolean =
            when (element) {
                is JsonNull -> true
                is JsonObject -> element.values.any(::containsNull)
                is JsonArray -> element.any(::containsNull)
                is JsonPrimitive -> false
            }

        private inline fun <M : Any, reified T : M> entry(
            type: String,
            serializer: KSerializer<T>,
            correlation: Correlation = Correlation.Required,
        ) = Entry<M>(type, T::class, serializer, correlation)

        val client =
            MessageCodec<ClientMessage>(
                "id",
                listOf(
                    entry("hello", Hello.serializer()),
                    entry("session.start", SessionStart.serializer()),
                    entry("heartbeat", Heartbeat.serializer()),
                    entry("session.close", SessionClose.serializer(), Correlation.None),
                    entry("pairing.begin", PairingBegin.serializer()),
                    entry("pairing.nonce", PairingNonce.serializer()),
                    entry("pairing.approve", PairingApprove.serializer()),
                    entry("pairing.revoke", PairingRevoke.serializer()),
                    entry("pointer.move", PointerMove.serializer(), Correlation.None),
                    entry("pointer.button", PointerButtonEvent.serializer(), Correlation.Optional),
                    entry("pointer.scroll", PointerScroll.serializer(), Correlation.None),
                    entry("keyboard.text", TypeText.serializer()),
                    entry("keyboard.key", KeyEvent.serializer()),
                    entry("clipboard.get_host", ClipboardGetHost.serializer()),
                    entry("clipboard.list_host", ClipboardListHost.serializer()),
                    entry("clipboard.set_host", ClipboardSetHost.serializer()),
                    entry("transfer.list", TransferList.serializer()),
                    entry("transfer.offer", TransferOffer.serializer()),
                    entry("transfer.request", TransferRequest.serializer()),
                    entry("transfer.cancel", TransferCancel.serializer()),
                ),
            )

        val host =
            MessageCodec<HostMessage>(
                "re",
                listOf(
                    entry("hello.ack", HelloAck.serializer()),
                    entry("session.ready", SessionReady.serializer()),
                    entry("capabilities", Capabilities.serializer(), Correlation.None),
                    entry("heartbeat", Heartbeat.serializer()),
                    entry("session.close", SessionClose.serializer(), Correlation.None),
                    entry("ack", Ack.serializer()),
                    entry("pairing.commit", PairingCommit.serializer()),
                    entry("pairing.challenge", PairingChallenge.serializer()),
                    entry("pairing.complete", PairingComplete.serializer()),
                    entry("clipboard.host_result", ClipboardHostResult.serializer()),
                    entry("clipboard.host_list", ClipboardHostList.serializer()),
                    entry("clipboard.status", ClipboardStatus.serializer()),
                    entry("transfer.list_result", TransferListResult.serializer()),
                    entry("transfer.accept", TransferAccept.serializer()),
                    entry("transfer.progress", TransferProgress.serializer(), Correlation.None),
                    entry("transfer.cancelled", TransferCancelled.serializer(), Correlation.Optional),
                    entry("transfer.complete", TransferComplete.serializer(), Correlation.None),
                    entry("error", ErrorReply.serializer(), Correlation.Optional),
                ),
            )
    }
}
