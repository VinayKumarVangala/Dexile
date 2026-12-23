package dev.dexile.app.net

import android.content.Context
import android.net.wifi.WifiManager
import android.os.Build
import java.net.InetAddress
import java.net.Socket
import javax.net.SocketFactory

/** Keeps the Wi-Fi radio awake during a session. Without it Android sleeps between packets and the pointer stutters. */
class FastWifi(
    context: Context,
) {
    @Suppress("DEPRECATION") // The replacement needs Android 10.
    private val mode =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            WifiManager.WIFI_MODE_FULL_LOW_LATENCY
        } else {
            WifiManager.WIFI_MODE_FULL_HIGH_PERF
        }
    private val lock =
        context.applicationContext
            .getSystemService(WifiManager::class.java)
            .createWifiLock(mode, "dexile:session")
            .apply { setReferenceCounted(false) }

    fun start() = lock.acquire()

    fun stop() {
        if (lock.isHeld) lock.release()
    }
}

/** Sends every small message at once. By default TCP holds one back until the last one is confirmed. */
internal object NoDelaySockets : SocketFactory() {
    private fun Socket.noDelay() = apply { tcpNoDelay = true }

    override fun createSocket() = Socket().noDelay()

    override fun createSocket(
        host: String,
        port: Int,
    ) = Socket(host, port).noDelay()

    override fun createSocket(
        host: String,
        port: Int,
        localHost: InetAddress,
        localPort: Int,
    ) = Socket(host, port, localHost, localPort).noDelay()

    override fun createSocket(
        host: InetAddress,
        port: Int,
    ) = Socket(host, port).noDelay()

    override fun createSocket(
        address: InetAddress,
        port: Int,
        localAddress: InetAddress,
        localPort: Int,
    ) = Socket(address, port, localAddress, localPort).noDelay()
}
