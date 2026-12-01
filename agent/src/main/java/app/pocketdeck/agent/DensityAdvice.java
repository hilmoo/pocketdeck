package app.pocketdeck.agent;

import net.bytebuddy.asm.Advice;

public final class DensityAdvice {
    private DensityAdvice() {}

    @Advice.OnMethodExit
    public static void apply(@Advice.Return(readOnly = false) float density) {
        density = MiniplayerScope.scaleFor(density);
    }
}
