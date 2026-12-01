package app.pocketdeck.shell

import android.content.Context
import android.net.nsd.NsdManager
import android.net.nsd.NsdServiceInfo
import android.net.wifi.WifiManager
import java.net.Inet4Address

private const val SERVICE_TYPE = "_pocketdeck._tcp."
private const val MULTICAST_LOCK_TAG = "pocketdeck-discovery"

/** Calls [onFound] on an arbitrary background thread for every IPv4 server that resolves. */
class ServerDiscovery(context: Context, private val onFound: (Server) -> Unit) {
    private val nsd = context.getSystemService(NsdManager::class.java)
    private val multicastLock = context.applicationContext
        .getSystemService(WifiManager::class.java)
        .createMulticastLock(MULTICAST_LOCK_TAG)
    private val pending = ArrayDeque<NsdServiceInfo>()
    private var resolving = false
    private var running = false

    private val discoveryListener = object : NsdManager.DiscoveryListener {
        override fun onServiceFound(service: NsdServiceInfo) = enqueue(service)
        override fun onServiceLost(service: NsdServiceInfo) = Unit
        override fun onDiscoveryStarted(serviceType: String) = Unit
        override fun onDiscoveryStopped(serviceType: String) = Unit
        override fun onStartDiscoveryFailed(serviceType: String, errorCode: Int) = Unit
        override fun onStopDiscoveryFailed(serviceType: String, errorCode: Int) = Unit
    }

    @Synchronized
    fun start() {
        if (running) return
        running = true
        multicastLock.setReferenceCounted(false)
        multicastLock.acquire()
        nsd.discoverServices(SERVICE_TYPE, NsdManager.PROTOCOL_DNS_SD, discoveryListener)
    }

    @Synchronized
    fun stop() {
        if (!running) return
        running = false
        pending.clear()
        runCatching { nsd.stopServiceDiscovery(discoveryListener) }
        if (multicastLock.isHeld) multicastLock.release()
    }

    @Synchronized
    private fun enqueue(service: NsdServiceInfo) {
        pending.addLast(service)
        resolveNext()
    }

    @Synchronized
    private fun resolveNext() {
        if (resolving || !running) return
        val next = pending.removeFirstOrNull() ?: return
        resolving = true
        // resolveService is the only resolver available below API 34 and still works above it.
        @Suppress("DEPRECATION")
        nsd.resolveService(next, object : NsdManager.ResolveListener {
            override fun onServiceResolved(resolved: NsdServiceInfo) {
                val host = resolved.host
                if (host is Inet4Address) host.hostAddress?.let { onFound(Server(it, resolved.port)) }
                finishResolving()
            }

            override fun onResolveFailed(failed: NsdServiceInfo, errorCode: Int) = finishResolving()
        })
    }

    @Synchronized
    private fun finishResolving() {
        resolving = false
        resolveNext()
    }
}
