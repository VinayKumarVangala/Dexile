package dev.dexile.app.net

import android.content.Context
import android.net.nsd.NsdManager
import android.net.nsd.NsdServiceInfo
import android.os.Handler
import android.os.Looper
import dev.dexile.protocol.isLocalAddress
import kotlinx.coroutines.channels.awaitClose
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.callbackFlow
import java.net.Inet4Address

/** A computer that announced itself. Nothing here is proof of identity. */
data class FoundHost(
    val name: String,
    val endpoint: Endpoint,
    val idHint: String,
    val os: String,
    /** It says that it pairs without approval. */
    val open: Boolean,
)

/** Lists hosts on the local network while it is collected. */
@Suppress("DEPRECATION") // The replacement for resolveService needs Android 14.
fun discoverHosts(context: Context): Flow<List<FoundHost>> =
    callbackFlow {
        val manager = context.getSystemService(NsdManager::class.java)
        val main = Handler(Looper.getMainLooper())
        val found = sortedMapOf<String, FoundHost>()
        val queue = ArrayDeque<NsdServiceInfo>()
        var resolving = false

        // Android resolves only one service at a time. Everything here runs on the main thread.
        fun resolveNext() {
            val service = queue.removeFirstOrNull() ?: return
            resolving = true
            manager.resolveService(
                service,
                object : NsdManager.ResolveListener {
                    override fun onServiceResolved(info: NsdServiceInfo) {
                        main.post {
                            read(info)?.let { found[info.serviceName] = it }
                            trySend(found.values.toList())
                            resolving = false
                            resolveNext()
                        }
                    }

                    override fun onResolveFailed(
                        info: NsdServiceInfo,
                        errorCode: Int,
                    ) {
                        main.post {
                            resolving = false
                            resolveNext()
                        }
                    }
                },
            )
        }

        val listener =
            object : NsdManager.DiscoveryListener {
                override fun onServiceFound(info: NsdServiceInfo) {
                    main.post {
                        queue += info
                        if (!resolving) resolveNext()
                    }
                }

                override fun onServiceLost(info: NsdServiceInfo) {
                    main.post {
                        found.remove(info.serviceName)
                        trySend(found.values.toList())
                    }
                }

                override fun onDiscoveryStarted(type: String) = Unit

                override fun onDiscoveryStopped(type: String) = Unit

                override fun onStartDiscoveryFailed(
                    type: String,
                    errorCode: Int,
                ) {
                    close()
                }

                override fun onStopDiscoveryFailed(
                    type: String,
                    errorCode: Int,
                ) = Unit
            }
        trySend(emptyList())
        manager.discoverServices("_dexile._tcp", NsdManager.PROTOCOL_DNS_SD, listener)
        awaitClose {
            try {
                manager.stopServiceDiscovery(listener)
            } catch (_: IllegalArgumentException) {
                // Discovery never started, so there is nothing to stop.
            }
        }
    }

@Suppress("DEPRECATION")
private fun read(info: NsdServiceInfo): FoundHost? {
    val address = (info.host as? Inet4Address)?.hostAddress?.takeIf(::isLocalAddress) ?: return null

    fun value(name: String) = info.attributes[name]?.toString(Charsets.UTF_8).orEmpty()
    val endpoint = Endpoint(address, info.port)
    return FoundHost(info.serviceName.take(64), endpoint, value("id"), value("os"), value("open") == "1")
}
