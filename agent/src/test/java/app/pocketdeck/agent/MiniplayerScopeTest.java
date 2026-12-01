package app.pocketdeck.agent;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

class MiniplayerScopeTest {
    @BeforeEach
    void useTwoTimes() {
        MiniplayerScope.configure(2.0f);
    }

    @AfterEach
    void resetState() {
        MiniplayerScope.exitDensityProvider();
        MiniplayerScope.configure(2.0f);
    }

    @Test
    void leavesDensityAloneOutsideAnyDensityProvider() {
        assertEquals(1.25f, MiniplayerScope.scaleFor(1.25f));
    }

    @Test
    void scalesDensityWhileTheMiniplayerDensityProviderRuns() {
        assertTrue(MiniplayerScope.enterDensityProvider(new FakeWindowScope("Miniplayer")));
        assertEquals(2.5f, MiniplayerScope.scaleFor(1.25f));
        MiniplayerScope.exitDensityProvider();
        assertEquals(1.25f, MiniplayerScope.scaleFor(1.25f));
    }

    @Test
    void ignoresOtherWindows() {
        assertFalse(MiniplayerScope.enterDensityProvider(new FakeWindowScope("Metrolist")));
        assertEquals(1.0f, MiniplayerScope.scaleFor(1.0f));
    }

    @Test
    void survivesObjectsWithoutAWindow() {
        assertFalse(MiniplayerScope.enterDensityProvider(new Object()));
    }

    @Test
    void parsesScaleArgument() {
        assertEquals(1.5f, AgentArguments.scale("scale=1.5"));
        assertEquals(1.0f, AgentArguments.scale("scale=1.0"));
        assertEquals(2.0f, AgentArguments.scale(null));
        assertEquals(2.0f, AgentArguments.scale("scale=abc"));
        assertEquals(2.0f, AgentArguments.scale("scale=9"));
    }

    @Test
    void scalesWindowSizeByTheSameFactor() {
        assertEquals(new java.awt.Dimension(840, 480), MiniplayerWindowResizer.scaled(new java.awt.Dimension(420, 240), 2.0f));
        assertEquals(new java.awt.Dimension(420, 240), MiniplayerWindowResizer.scaled(new java.awt.Dimension(420, 240), 1.0f));
    }

    @Test
    void coverUrlGetsNewIdentityOnlyForMiniplayerCallersAfterARefreshRequest() {
        String url = "https://lh3.googleusercontent.com/abc=s0";
        assertEquals(url, FakeMiniplayerKt.cover(url));
        CoverRefresh.requestFreshCoverLoad();
        assertEquals(url, CoverRefresh.apply(url));
        String refreshed = FakeMiniplayerKt.cover(url);
        assertTrue(refreshed.startsWith(url + "#metrolist-refresh="));
        assertEquals(refreshed, FakeMiniplayerKt.cover(url + "#metrolist-refresh=1"));
        assertEquals("", FakeMiniplayerKt.cover(""));
        assertEquals(null, FakeMiniplayerKt.cover(null));
    }

    static final class FakeMiniplayerKt {
        static String cover(String url) {
            return CoverRefresh.apply(url);
        }
    }

    public static final class FakeWindowScope {
        private final FakeWindow window;

        FakeWindowScope(String title) {
            window = new FakeWindow(title);
        }

        public FakeWindow getAwtWindow() {
            return window;
        }
    }

    public static final class FakeWindow {
        private final String title;

        FakeWindow(String title) {
            this.title = title;
        }

        public String getTitle() {
            return title;
        }
    }
}
