package dev.dexile.app.net

import android.content.Context
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.net.NetworkRequest
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.channels.awaitClose
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.callbackFlow
import kotlinx.coroutines.flow.catch
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.emitAll
import kotlinx.coroutines.flow.flatMapLatest
import kotlinx.coroutines.flow.flow

/** The current Wi-Fi network, or null. A phone that shares its own hotspot also has none. */
fun wifiNetworks(context: Context): Flow<Network?> =
    callbackFlow {
        val manager = context.getSystemService(ConnectivityManager::class.java)
        val callback =
            object : ConnectivityManager.NetworkCallback() {
                private var current: Network? = null

                override fun onAvailable(network: Network) {
                    current = network
                    trySend(network)
                }

                override fun onLost(network: Network) {
                    if (network != current) return
                    current = null
                    trySend(null)
                }
            }
        // A local network without internet access is enough.
        val request =
            NetworkRequest
                .Builder()
                .addTransportType(NetworkCapabilities.TRANSPORT_WIFI)
                .removeCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)
                .build()
        trySend(null)
        manager.registerNetworkCallback(request, callback)
        awaitClose { manager.unregisterNetworkCallback(callback) }
    }.distinctUntilChanged()

/** Starts the search again whenever the phone joins a network. */
@OptIn(ExperimentalCoroutinesApi::class)
fun discoverOnEveryNetwork(context: Context): Flow<List<FoundHost>> =
    wifiNetworks(context).flatMapLatest {
        flow {
            emitAll(discoverHosts(context))
        }.catch { emit(emptyList()) }
    }
