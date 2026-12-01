package app.pocketdeck.agent;

public final class CoverRefresh {
    private static final String REFRESH_FRAGMENT = "#metrolist-refresh=";
    private static volatile int revision;

    private CoverRefresh() {}

    static void requestFreshCoverLoad() {
        revision++;
    }

    /** Gives the miniplayer's cover URL a new cache identity after scaling up, so it is decoded at the new size; other callers and unscaled state see {@code url} unchanged. */
    public static String apply(String url) {
        int current = revision;
        if (url == null || url.isBlank() || current == 0 || !MiniplayerScope.scaling() || !MiniplayerScope.calledFromMiniplayer()) {
            return url;
        }
        int fragmentStart = url.indexOf('#');
        String withoutFragment = fragmentStart < 0 ? url : url.substring(0, fragmentStart);
        return withoutFragment + REFRESH_FRAGMENT + current;
    }
}
