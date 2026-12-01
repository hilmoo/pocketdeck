package app.pocketdeck.agent;

final class AgentArguments {
    static final float DEFAULT_SCALE = 2.0f;
    private static final float MIN_SCALE = 1.0f;
    private static final float MAX_SCALE = 4.0f;
    private static final String SCALE_PREFIX = "scale=";

    private AgentArguments() {}

    /** Reads {@code scale=<number>} from the agent argument string; anything missing or invalid yields the default. */
    static float scale(String arguments) {
        if (arguments == null || !arguments.startsWith(SCALE_PREFIX)) {
            return DEFAULT_SCALE;
        }
        try {
            float scale = Float.parseFloat(arguments.substring(SCALE_PREFIX.length()));
            return scale >= MIN_SCALE && scale <= MAX_SCALE ? scale : DEFAULT_SCALE;
        } catch (NumberFormatException invalid) {
            return DEFAULT_SCALE;
        }
    }
}
