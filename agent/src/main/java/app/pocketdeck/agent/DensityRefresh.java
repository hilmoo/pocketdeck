package app.pocketdeck.agent;

import java.lang.instrument.Instrumentation;
import java.lang.reflect.Method;

final class DensityRefresh {
    private static final String SETTINGS_CLASS = "com.metrolist.shared.settings.Settings";
    private static final float NUDGE = 0.001f;

    private DensityRefresh() {}

    /** Writes the density setting to a different value and straight back so Compose re-reads it; the stored value ends unchanged. */
    static void forceRecomposition(Instrumentation instrumentation) {
        try {
            Class<?> settingsClass = loadedSettingsClass(instrumentation);
            if (settingsClass == null) {
                AgentLog.write("Settings class not loaded yet; skipping refresh");
                return;
            }
            Object companion = settingsClass.getField("Companion").get(null);
            Object shared = companion.getClass().getMethod("getShared").invoke(companion);
            Method read = settingsClass.getMethod("getDensityScaleFactor");
            Method write = settingsClass.getMethod("setDensityScaleFactor", float.class);
            float current = (float) read.invoke(shared);
            write.invoke(shared, current + NUDGE);
            write.invoke(shared, current);
        } catch (ReflectiveOperationException | RuntimeException failure) {
            AgentLog.write("refresh failed: " + failure);
        }
    }

    private static Class<?> loadedSettingsClass(Instrumentation instrumentation) {
        for (Class<?> loaded : instrumentation.getAllLoadedClasses()) {
            if (SETTINGS_CLASS.equals(loaded.getName())) {
                return loaded;
            }
        }
        return null;
    }
}
