package app.pocketdeck.agent;

import java.lang.reflect.Method;

public final class MiniplayerScope {
    private static final String MINIPLAYER_TITLE = "Miniplayer";
    private static final String MINIPLAYER_CLASS_MARKER = "MiniplayerKt";
    private static final String WINDOW_GETTER = "getAwtWindow";
    private static final ThreadLocal<Boolean> INSIDE_MINIPLAYER_DENSITY_PROVIDER = new ThreadLocal<>();
    private static volatile float scaleFactor = AgentArguments.DEFAULT_SCALE;
    private static volatile boolean firstUseLogged;

    private MiniplayerScope() {}

    static void configure(float scale) {
        scaleFactor = scale;
    }

    /** Called when a window's density provider starts; returns true when that window is the miniplayer and {@link #exitDensityProvider()} must follow. */
    public static boolean enterDensityProvider(Object windowScope) {
        try {
            if (!MINIPLAYER_TITLE.equals(windowTitle(windowScope))) {
                return false;
            }
            INSIDE_MINIPLAYER_DENSITY_PROVIDER.set(Boolean.TRUE);
            return true;
        } catch (ReflectiveOperationException | RuntimeException failure) {
            return false;
        }
    }

    public static void exitDensityProvider() {
        INSIDE_MINIPLAYER_DENSITY_PROVIDER.remove();
    }

    /** Returns {@code density} multiplied by the miniplayer scale while the miniplayer's density provider is running, otherwise unchanged. */
    public static float scaleFor(float density) {
        if (INSIDE_MINIPLAYER_DENSITY_PROVIDER.get() == null) {
            return density;
        }
        if (!firstUseLogged) {
            firstUseLogged = true;
            AgentLog.write("miniplayer density " + density + " -> " + density * scaleFactor);
        }
        return density * scaleFactor;
    }

    static boolean scaling() {
        return scaleFactor > 1.0f;
    }

    static boolean calledFromMiniplayer() {
        return StackWalker.getInstance()
                .walk(frames -> frames.anyMatch(frame -> frame.getClassName().contains(MINIPLAYER_CLASS_MARKER)));
    }

    static String windowTitle(Object windowScope) throws ReflectiveOperationException {
        Method getter = windowScope.getClass().getMethod(WINDOW_GETTER);
        getter.setAccessible(true);
        Object window = getter.invoke(windowScope);
        if (window instanceof java.awt.Frame frame) {
            return frame.getTitle();
        }
        Method title = window.getClass().getMethod("getTitle");
        title.setAccessible(true);
        return (String) title.invoke(window);
    }
}
