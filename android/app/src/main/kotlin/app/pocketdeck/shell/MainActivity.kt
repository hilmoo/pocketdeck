package app.pocketdeck.shell

import android.annotation.SuppressLint
import android.app.Activity
import android.app.AlertDialog
import android.graphics.Color
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.view.ViewGroup
import android.view.WindowInsets
import android.view.WindowInsetsController
import android.view.WindowManager
import android.net.http.SslError
import android.webkit.CookieManager
import android.webkit.SslErrorHandler
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.FrameLayout

private const val SEARCH_TIMEOUT_MS = 8_000L
private const val RETRY_DELAY_MS = 3_000L

class MainActivity : Activity() {
    private val main = Handler(Looper.getMainLooper())
    private lateinit var webView: WebView
    private lateinit var status: ConnectionStatusView
    private lateinit var store: LastServerStore
    private lateinit var pins: CertificatePins
    private var prompt: AlertDialog? = null
    private var discovery: ServerDiscovery? = null
    private var attempt = 0
    private var current: Server? = null

    // The deck UI is a JavaScript web app, so WebView JavaScript must be on.
    @SuppressLint("SetJavaScriptEnabled")
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        store = LastServerStore(this)
        pins = CertificatePins(this)
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        window.setBackgroundDrawable(android.graphics.drawable.ColorDrawable(Color.BLACK))
        window.setDecorFitsSystemWindows(false)
        window.attributes = window.attributes.apply {
            layoutInDisplayCutoutMode = WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES
        }
        webView = WebView(this).apply {
            setBackgroundColor(Color.BLACK)
            overScrollMode = WebView.OVER_SCROLL_NEVER
            isHapticFeedbackEnabled = false
            setOnLongClickListener { true }
            settings.javaScriptEnabled = true
            settings.domStorageEnabled = true
            webViewClient = DeckWebViewClient()
        }
        status = ConnectionStatusView(this, onRetry = ::connect)
        val match = ViewGroup.LayoutParams.MATCH_PARENT
        setContentView(FrameLayout(this).apply {
            addView(webView, FrameLayout.LayoutParams(match, match))
            addView(status, FrameLayout.LayoutParams(match, match))
        })
    }

    override fun onResume() {
        super.onResume()
        hideSystemBars()
        val server = current
        if (server == null) {
            connect()
        } else {
            Thread { if (server.probe() == null) main.post { onConnectionLost() } }.start()
        }
    }

    override fun onPause() {
        super.onPause()
        CookieManager.getInstance().flush()
        discovery?.stop()
        main.removeCallbacksAndMessages(null)
        prompt?.dismiss()
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (hasFocus) hideSystemBars()
    }

    private fun hideSystemBars() {
        window.insetsController?.apply {
            hide(WindowInsets.Type.systemBars())
            systemBarsBehavior = WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        }
    }

    private fun connect() {
        main.removeCallbacksAndMessages(null)
        val thisAttempt = ++attempt
        current = null
        status.showSearching()
        discovery?.stop()
        discovery = ServerDiscovery(this) { server -> offer(thisAttempt, server) }.also { it.start() }
        store.load()?.let { offer(thisAttempt, it) }
        main.postDelayed({
            if (thisAttempt == attempt && current == null) {
                status.showNotFound()
                main.postDelayed(::connect, RETRY_DELAY_MS)
            }
        }, SEARCH_TIMEOUT_MS)
    }

    private fun offer(forAttempt: Int, server: Server) {
        Thread {
            val seen = server.probe() ?: return@Thread
            main.post {
                if (forAttempt != attempt || current != null) return@post
                when (pins.check(server.host, seen)) {
                    PinCheck.Trusted -> open(server)
                    PinCheck.FirstContact -> askToTrust(forAttempt, server, seen, R.string.trust_new_message)
                    PinCheck.Changed -> askToTrust(forAttempt, server, seen, R.string.trust_changed_message)
                }
            }
        }.start()
    }

    private fun askToTrust(forAttempt: Int, server: Server, seen: CertificateFingerprint, messageRes: Int) {
        if (prompt?.isShowing == true) return
        prompt = AlertDialog.Builder(this)
            .setTitle(R.string.trust_title)
            .setMessage(getString(messageRes, server.host, seen.short))
            .setCancelable(false)
            .setPositiveButton(R.string.trust) { _, _ ->
                pins.pin(server.host, seen)
                if (forAttempt == attempt && current == null) open(server)
            }
            .setNegativeButton(R.string.cancel) { _, _ -> status.showNotFound() }
            .show()
    }

    private fun open(server: Server) {
        current = server
        store.save(server)
        discovery?.stop()
        main.removeCallbacksAndMessages(null)
        webView.loadUrl(server.baseUrl)
    }

    private fun onConnectionLost() {
        if (current == null) return
        current = null
        attempt++
        webView.loadUrl(BLANK_PAGE)
        status.showLost()
        main.postDelayed(::connect, RETRY_DELAY_MS)
    }

    private inner class DeckWebViewClient : WebViewClient() {
        override fun onPageFinished(view: WebView, url: String) {
            if (url == current?.baseUrl) status.hide()
        }

        override fun onReceivedSslError(view: WebView, handler: SslErrorHandler, error: SslError) {
            val presented = error.certificate.x509Certificate
            val pinned = current?.let { pins.pinned(it.host) }
            if (presented != null && pinned == CertificateFingerprint.of(presented)) handler.proceed() else handler.cancel()
        }

        override fun onReceivedError(view: WebView, request: WebResourceRequest, error: WebResourceError) {
            if (request.isForMainFrame && request.url.toString() == current?.baseUrl) onConnectionLost()
        }
    }

    private companion object {
        const val BLANK_PAGE = "about:blank"
    }
}
