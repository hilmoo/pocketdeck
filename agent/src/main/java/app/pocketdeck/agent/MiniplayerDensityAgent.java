package app.pocketdeck.agent;

import static net.bytebuddy.matcher.ElementMatchers.named;

import java.lang.instrument.Instrumentation;
import net.bytebuddy.agent.builder.AgentBuilder;
import net.bytebuddy.asm.Advice;

public final class MiniplayerDensityAgent {
    private static final String DENSITY_STEP_CLASS = "com.metrolist.shared.settings.DensityScale";
    private static final String DENSITY_STEP_VALUE = "getValue";
    private static final String DENSITY_PROVIDER_CLASS = "com.metrolist.desktop.ui.DesktopDensityProviderKt";
    private static final String DENSITY_PROVIDER_METHOD = "DesktopDensityProvider";
    private static final String IMAGE_CLASS = "com.metrolist.desktop.ui.components.ComponentsKt";
    private static final String IMAGE_METHOD = "AsyncImage";
    private static final long LAYOUT_SETTLE_MILLIS = 1500;
    private static final long WIGGLE_HOLD_MILLIS = 300;
    private static final float DENSITY_WIGGLE = 1.001f;

    private static boolean hookInstalled;
    private static volatile float activeScale = 1.0f;

    private MiniplayerDensityAgent() {}

    public static void premain(String arguments, Instrumentation instrumentation) {
        activate(arguments, instrumentation, MiniplayerWindowResizer.startupDelayMillis());
    }

    public static void agentmain(String arguments, Instrumentation instrumentation) {
        activate(arguments, instrumentation, 0);
    }

    private static synchronized void activate(String arguments, Instrumentation instrumentation, long firstPollDelayMillis) {
        float scale = AgentArguments.scale(arguments);
        installHookOnce(instrumentation);
        boolean loadedAtStartup = firstPollDelayMillis > 0;
        if (scale == activeScale && !loadedAtStartup) {
            return;
        }
        activeScale = scale;
        MiniplayerScope.configure(scale);
        MiniplayerWindowResizer.instance().setScale(scale, firstPollDelayMillis);
        if (!loadedAtStartup) {
            DensityRefresh.forceRecomposition(instrumentation);
            if (scale > 1.0f) {
                refreshCoverOnceLayoutSettles(scale, instrumentation);
            }
        }
        AgentLog.write("miniplayer scale " + scale);
    }

    private static void refreshCoverOnceLayoutSettles(float scale, Instrumentation instrumentation) {
        Thread refresher = new Thread(() -> {
            if (!sleepQuietly(LAYOUT_SETTLE_MILLIS)) {
                return;
            }
            if (activeScale != scale) {
                return;
            }
            CoverRefresh.requestFreshCoverLoad();
            MiniplayerScope.configure(scale * DENSITY_WIGGLE);
            DensityRefresh.forceRecomposition(instrumentation);
            sleepQuietly(WIGGLE_HOLD_MILLIS);
            MiniplayerScope.configure(activeScale);
            DensityRefresh.forceRecomposition(instrumentation);
        }, "pocketdeck-cover-refresh");
        refresher.setDaemon(true);
        refresher.start();
    }

    private static boolean sleepQuietly(long millis) {
        try {
            Thread.sleep(millis);
            return true;
        } catch (InterruptedException interrupted) {
            Thread.currentThread().interrupt();
            return false;
        }
    }

    private static void installHookOnce(Instrumentation instrumentation) {
        if (hookInstalled) {
            return;
        }
        hookInstalled = true;
        System.setProperty("net.bytebuddy.experimental", "true");
        new AgentBuilder.Default()
                .disableClassFormatChanges()
                .with(AgentBuilder.RedefinitionStrategy.RETRANSFORMATION)
                .with(new AgentLogListener())
                .type(named(DENSITY_STEP_CLASS))
                .transform((builder, type, loader, module, domain) ->
                        builder.visit(Advice.to(DensityAdvice.class).on(named(DENSITY_STEP_VALUE))))
                .type(named(DENSITY_PROVIDER_CLASS))
                .transform((builder, type, loader, module, domain) ->
                        builder.visit(Advice.to(DensityProviderAdvice.class).on(named(DENSITY_PROVIDER_METHOD))))
                .type(named(IMAGE_CLASS))
                .transform((builder, type, loader, module, domain) ->
                        builder.visit(Advice.to(CoverAdvice.class).on(named(IMAGE_METHOD))))
                .installOn(instrumentation);
    }
}
