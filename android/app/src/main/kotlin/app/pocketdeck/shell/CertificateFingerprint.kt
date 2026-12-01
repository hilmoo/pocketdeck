package app.pocketdeck.shell

import java.security.MessageDigest
import java.security.cert.X509Certificate

private const val SHORT_BYTES = 8

@JvmInline
value class CertificateFingerprint(val hex: String) {
    /** Matches the fingerprint the PC shows when pairing. */
    val short: String
        get() = hex.take(SHORT_BYTES * 2).uppercase().chunked(4).joinToString(" ")

    companion object {
        fun of(certificate: X509Certificate) = CertificateFingerprint(
            MessageDigest.getInstance("SHA-256").digest(certificate.encoded).joinToString("") { "%02x".format(it) },
        )
    }
}
