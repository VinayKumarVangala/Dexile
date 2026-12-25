package dev.dexile.app.net

import android.annotation.SuppressLint
import dev.dexile.protocol.Bytes32
import dev.dexile.protocol.ClientKind
import dev.dexile.protocol.ClientMessage
import dev.dexile.protocol.DisplayName
import dev.dexile.protocol.Envelope
import dev.dexile.protocol.ErrorCode
import dev.dexile.protocol.ErrorReply
import dev.dexile.protocol.Hello
import dev.dexile.protocol.HelloAck
import dev.dexile.protocol.HostMessage
import dev.dexile.protocol.MessageCodec
import dev.dexile.protocol.PROTOCOL_VERSION
import dev.dexile.protocol.ProtocolException
import dev.dexile.protocol.RequestId
import dev.dexile.protocol.VersionString
import dev.dexile.protocol.hostFingerprint
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.TimeoutCancellationException
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.channels.ReceiveChannel
import kotlinx.coroutines.withTimeout
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.Response
import okhttp3.WebSocket
import okhttp3.WebSocketListener
import java.io.IOException
import java.security.SecureRandom
import java.security.cert.CertificateException
import java.security.cert.X509Certificate
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicLong
import javax.net.ssl.SSLContext
import javax.net.ssl.X509TrustManager

data class Endpoint(
    val address: String,
    val port: Int,
) {
    override fun toString() = "$address:$port"
}

/** The host refused a request. */
class HostRefused(
    val code: ErrorCode,
    message: String,
) : IOException(message)

/** The computer at this address is not the one that was paired. */
class IdentityChanged : IOException("This is not the computer that you paired.")

class HostUnreachable(
    cause: Throwable?,
) : IOException("The computer did not answer.", cause)

/**
 * Accepts exactly one host key. TLS then proves that the host holds the private key, so no certificate
 * authority or host name is needed. Without an expected key, the key is recorded and the user must
 * compare a pairing code before anything is trusted.
 */
@SuppressLint("CustomX509TrustManager")
private class PinnedTrust(
    private val expected: Bytes32?,
) : X509TrustManager {
    @Volatile
    var seen: Bytes32? = null

    override fun checkServerTrusted(
        chain: Array<X509Certificate>,
        authType: String,
    ) {
        val key = hostFingerprint(chain.first().publicKey.encoded)
        // One connection attempt must never mix two identities.
        val required = expected ?: seen
        if (required != null && required != key) {
            throw CertificateException("Host key does not match", IdentityChanged())
        }
        seen = key
    }

    override fun checkClientTrusted(
        chain: Array<X509Certificate>,
        authType: String,
    ) = throw CertificateException("Not a server")

    override fun getAcceptedIssuers(): Array<X509Certificate> = emptyArray()
}

/** One TLS WebSocket connection to a host. It cannot be reused after it closes. */
class HostConnection private constructor(
    val endpoint: Endpoint,
    private val trust: PinnedTrust,
) {
    /** Also used for file content, so that it has the same pinned key. */
    val http: OkHttpClient =
        OkHttpClient
            .Builder()
            .socketFactory(NoDelaySockets)
            .sslSocketFactory(
                SSLContext.getInstance("TLS").apply { init(null, arrayOf(trust), SecureRandom()) }.socketFactory,
                trust,
            )
            // The pinned key identifies the host. Its address can change.
            .hostnameVerifier { _, _ -> true }
            .followRedirects(false)
            .connectTimeout(4, TimeUnit.SECONDS)
            .readTimeout(30, TimeUnit.SECONDS)
            .writeTimeout(30, TimeUnit.SECONDS)
            .build()

    private val waiting = ConcurrentHashMap<RequestId, CompletableDeferred<HostMessage>>()
    private val eventChannel = Channel<HostMessage>(Channel.UNLIMITED)
    private val opened = CompletableDeferred<Unit>()
    private val nextId = AtomicLong()

    @Volatile
    private var closed = false
    private lateinit var socket: WebSocket

    lateinit var hello: HelloAck
        private set

    /** Messages that are not replies. It closes when the connection ends. */
    val events: ReceiveChannel<HostMessage> get() = eventChannel

    private suspend fun open(
        deviceName: DisplayName,
        appVersion: VersionString,
    ) {
        val request = Request.Builder().url("https://$endpoint/v1/ws").build()
        socket = http.newWebSocket(request, Listener())
        opened.await()
        val greeting = Hello(listOf(PROTOCOL_VERSION), ClientKind.Android, deviceName, appVersion)
        hello = request<HelloAck>(greeting)
        if (hello.hostFingerprint != trust.seen) throw IdentityChanged()
    }

    /** Sends a message that has no reply. Returns false if the connection is closed. */
    fun send(message: ClientMessage): Boolean = socket.send(MessageCodec.client.encode(Envelope(message)))

    /** Sends only if nothing is waiting, so that old movement is dropped instead of queued. */
    fun sendIfIdle(message: ClientMessage) {
        if (socket.queueSize() < MAX_QUEUED_BYTES) send(message)
    }

    /** Sends a request and waits for its reply. */
    suspend inline fun <reified T : HostMessage> request(
        message: ClientMessage,
        timeoutMillis: Long = 10_000,
    ): T = ask(message, timeoutMillis) as? T ?: throw ProtocolException("The computer sent an unexpected reply.")

    suspend fun ask(
        message: ClientMessage,
        timeoutMillis: Long,
    ): HostMessage {
        val id = RequestId("r${nextId.incrementAndGet()}")
        val reply = CompletableDeferred<HostMessage>()
        waiting[id] = reply
        try {
            if (closed || !socket.send(MessageCodec.client.encode(Envelope(message, id)))) {
                throw HostUnreachable(null)
            }
            val answer = withTimeout(timeoutMillis) { reply.await() }
            if (answer is ErrorReply) throw HostRefused(answer.code, answer.message)
            return answer
        } catch (error: TimeoutCancellationException) {
            throw HostUnreachable(error)
        } finally {
            waiting.remove(id)
        }
    }

    fun close() {
        socket.close(NORMAL_CLOSURE, null)
        finish(null)
    }

    fun abort() {
        socket.cancel()
        finish(null)
    }

    private fun finish(cause: Throwable?) {
        val error =
            generateSequence(cause) { it.cause }.filterIsInstance<IdentityChanged>().firstOrNull()
                ?: HostUnreachable(cause)
        closed = true
        opened.completeExceptionally(error)
        eventChannel.close()
        waiting.values.forEach { it.completeExceptionally(error) }
        http.dispatcher.cancelAll()
        http.connectionPool.evictAll()
    }

    private inner class Listener : WebSocketListener() {
        override fun onOpen(
            webSocket: WebSocket,
            response: Response,
        ) {
            opened.complete(Unit)
        }

        override fun onMessage(
            webSocket: WebSocket,
            text: String,
        ) {
            val envelope =
                try {
                    MessageCodec.host.decode(text)
                } catch (error: ProtocolException) {
                    webSocket.cancel()
                    finish(error)
                    return
                }
            val reply = envelope.correlation?.let(waiting::get)
            if (reply != null) {
                reply.complete(envelope.message)
            } else if (envelope.correlation == null) {
                eventChannel.trySend(envelope.message)
            }
        }

        override fun onClosing(
            webSocket: WebSocket,
            code: Int,
            reason: String,
        ) {
            webSocket.close(NORMAL_CLOSURE, null)
            finish(null)
        }

        override fun onFailure(
            webSocket: WebSocket,
            t: Throwable,
            response: Response?,
        ) = finish(t)
    }

    companion object {
        private const val NORMAL_CLOSURE = 1000
        private const val MAX_QUEUED_BYTES = 2_048L

        /** Connects and exchanges versions. [expected] is the pinned host key, or null for a first pairing. */
        suspend fun open(
            endpoint: Endpoint,
            expected: Bytes32?,
            deviceName: DisplayName,
            appVersion: VersionString,
        ): HostConnection {
            val connection = HostConnection(endpoint, PinnedTrust(expected))
            try {
                connection.open(deviceName, appVersion)
            } catch (error: Throwable) {
                connection.abort()
                throw error
            }
            return connection
        }
    }
}
