package app.pocketdeck.shell

import android.content.Context

private const val PREFS_NAME = "certificate_pins"

sealed interface PinCheck {
    data object Trusted : PinCheck
    data object FirstContact : PinCheck
    data object Changed : PinCheck
}

/** Remembers which certificate each PC presented when the person accepted it. */
class CertificatePins(context: Context) {
    private val prefs = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)

    fun check(host: String, seen: CertificateFingerprint): PinCheck {
        val pinned = prefs.getString(host, null) ?: return PinCheck.FirstContact
        return if (pinned == seen.hex) PinCheck.Trusted else PinCheck.Changed
    }

    fun pin(host: String, fingerprint: CertificateFingerprint) {
        prefs.edit().putString(host, fingerprint.hex).apply()
    }

    fun pinned(host: String): CertificateFingerprint? = prefs.getString(host, null)?.let(::CertificateFingerprint)
}
