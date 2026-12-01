package app.pocketdeck.shell

import java.io.IOException
import java.net.URL
import java.security.SecureRandom
import java.security.cert.X509Certificate
import javax.net.ssl.HttpsURLConnection
import javax.net.ssl.SSLContext
import javax.net.ssl.X509TrustManager

private const val PROBE_TIMEOUT_MS = 1500

data class Server(val host: String, val port: Int) {
    val baseUrl: String get() = "https://$host:$port/"
    val healthUrl: String get() = "${baseUrl}health"

    /**
     * Returns the certificate the server presented if it answered the health check, otherwise null.
     * The certificate is not trusted here; callers compare it with [CertificatePins] before using the server.
     */
    fun probe(): CertificateFingerprint? {
        val presented = PresentedCertificate()
        return try {
            val connection = URL(healthUrl).openConnection() as HttpsURLConnection
            connection.sslSocketFactory = SSLContext.getInstance("TLS").apply {
                init(null, arrayOf(presented), SecureRandom())
            }.socketFactory
            connection.setHostnameVerifier { _, _ -> true }
            connection.connectTimeout = PROBE_TIMEOUT_MS
            connection.readTimeout = PROBE_TIMEOUT_MS
            try {
                if (connection.responseCode == HttpsURLConnection.HTTP_OK) presented.fingerprint else null
            } finally {
                connection.disconnect()
            }
        } catch (_: IOException) {
            null
        }
    }
}

private class PresentedCertificate : X509TrustManager {
    @Volatile
    var fingerprint: CertificateFingerprint? = null

    override fun checkServerTrusted(chain: Array<X509Certificate>, authType: String) {
        fingerprint = CertificateFingerprint.of(chain.first())
    }

    override fun checkClientTrusted(chain: Array<X509Certificate>, authType: String) = Unit

    override fun getAcceptedIssuers(): Array<X509Certificate> = emptyArray()
}
