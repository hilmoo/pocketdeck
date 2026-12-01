package app.pocketdeck.agent;

import java.awt.Dimension;
import java.awt.EventQueue;
import java.awt.Frame;
import java.awt.Window;
import java.util.Map;
import java.util.WeakHashMap;

final class MiniplayerWindowResizer {
    private static final String MINIPLAYER_TITLE = "Miniplayer";
    private static final long STARTUP_DELAY_MILLIS = 5000;
    private static final long POLL_INTERVAL_MILLIS = 1000;
    private static final MiniplayerWindowResizer INSTANCE = new MiniplayerWindowResizer();

    private final Map<Window, TrackedSize> tracked = new WeakHashMap<>();
    private volatile float scale = 1.0f;
    private boolean polling;

    private static final class TrackedSize {
        final Dimension base;
        float appliedScale = 1.0f;

        TrackedSize(Dimension size) {
            base = size;
        }
    }

    private MiniplayerWindowResizer() {}

    static MiniplayerWindowResizer instance() {
        return INSTANCE;
    }

    static long startupDelayMillis() {
        return STARTUP_DELAY_MILLIS;
    }

    synchronized void setScale(float newScale, long firstPollDelayMillis) {
        scale = newScale;
        if (firstPollDelayMillis == 0) {
            EventQueue.invokeLater(this::scaleMiniplayerWindows);
        }
        if (!polling) {
            polling = true;
            Thread poller = new Thread(() -> pollForever(firstPollDelayMillis), "pocketdeck-miniplayer-resizer");
            poller.setDaemon(true);
            poller.start();
        }
    }

    private void pollForever(long firstPollDelayMillis) {
        if (!sleep(firstPollDelayMillis)) {
            return;
        }
        while (true) {
            EventQueue.invokeLater(this::scaleMiniplayerWindows);
            if (!sleep(POLL_INTERVAL_MILLIS)) {
                return;
            }
        }
    }

    private static boolean sleep(long millis) {
        try {
            Thread.sleep(millis);
            return true;
        } catch (InterruptedException interrupted) {
            Thread.currentThread().interrupt();
            return false;
        }
    }

    private void scaleMiniplayerWindows() {
        for (Window window : Window.getWindows()) {
            if (window instanceof Frame frame && frame.isShowing() && MINIPLAYER_TITLE.equals(frame.getTitle())) {
                resize(frame);
            }
        }
    }

    private void resize(Frame frame) {
        TrackedSize size = tracked.computeIfAbsent(frame, ignored -> new TrackedSize(frame.getSize()));
        if (size.appliedScale == scale) {
            return;
        }
        Dimension current = frame.getSize();
        Dimension desired = scaled(size.base, scale);
        size.appliedScale = scale;
        frame.setSize(desired);
        AgentLog.write("miniplayer window " + current.width + "x" + current.height + " -> " + desired.width + "x" + desired.height);
    }

    static Dimension scaled(Dimension size, float scale) {
        return new Dimension(Math.round(size.width * scale), Math.round(size.height * scale));
    }
}
