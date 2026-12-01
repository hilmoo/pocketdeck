package app.pocketdeck.shell

import java.net.HttpURLConnection
import java.net.URL

private const val PROBE_TIMEOUT_MS = 1500

data class Server(val host: String, val port: Int) {
    val baseUrl: String get() = "http://$host:$port/"
    val healthUrl: String get() = "${baseUrl}health"

    fun isReachable(): Boolean = try {
        val connection = URL(healthUrl).openConnection() as HttpURLConnection
        connection.connectTimeout = PROBE_TIMEOUT_MS
        connection.readTimeout = PROBE_TIMEOUT_MS
        try {
            connection.responseCode == HttpURLConnection.HTTP_OK
        } finally {
            connection.disconnect()
        }
    } catch (_: java.io.IOException) {
        false
    }
}
