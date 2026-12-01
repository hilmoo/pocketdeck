package app.pocketdeck.shell

import android.content.Context

private const val PREFS_NAME = "last_server"
private const val KEY_HOST = "host"
private const val KEY_PORT = "port"

class LastServerStore(context: Context) {
    private val prefs = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)

    fun load(): Server? {
        val host = prefs.getString(KEY_HOST, null) ?: return null
        return Server(host, prefs.getInt(KEY_PORT, 0))
    }

    fun save(server: Server) {
        prefs.edit().putString(KEY_HOST, server.host).putInt(KEY_PORT, server.port).apply()
    }
}
