package app.pocketdeck.shell

import android.content.Context
import android.graphics.Color
import android.view.Gravity
import android.view.View
import android.widget.Button
import android.widget.LinearLayout
import android.widget.TextView

private const val BACKGROUND_COLOR = 0xFF0D0F14.toInt()
private const val MESSAGE_SIZE_SP = 18f
private const val PADDING_DP = 32

class ConnectionStatusView(context: Context, onRetry: () -> Unit) : LinearLayout(context) {
    private val message = TextView(context)
    private val retry = Button(context)

    init {
        orientation = VERTICAL
        gravity = Gravity.CENTER
        setBackgroundColor(BACKGROUND_COLOR)
        val padding = (PADDING_DP * resources.displayMetrics.density).toInt()
        setPadding(padding, padding, padding, padding)
        message.setTextColor(Color.WHITE)
        message.textSize = MESSAGE_SIZE_SP
        message.gravity = Gravity.CENTER
        retry.text = context.getString(R.string.try_again)
        retry.setOnClickListener { onRetry() }
        addView(message)
        addView(retry)
        isClickable = true
    }

    fun showSearching() = show(R.string.searching, retryVisible = false)

    fun showNotFound() = show(R.string.not_found, retryVisible = true)

    fun showLost() = show(R.string.lost, retryVisible = true)

    fun hide() {
        visibility = GONE
    }

    private fun show(messageRes: Int, retryVisible: Boolean) {
        message.setText(messageRes)
        retry.visibility = if (retryVisible) VISIBLE else View.GONE
        visibility = VISIBLE
    }
}
