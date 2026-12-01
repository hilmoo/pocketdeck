package app.pocketdeck.agent;

import net.bytebuddy.asm.Advice;

public final class DensityProviderAdvice {
    private DensityProviderAdvice() {}

    @Advice.OnMethodEnter
    public static boolean enter(@Advice.Argument(0) Object windowScope) {
        return MiniplayerScope.enterDensityProvider(windowScope);
    }

    @Advice.OnMethodExit(onThrowable = Throwable.class)
    public static void exit(@Advice.Enter boolean enteredMiniplayer) {
        if (enteredMiniplayer) {
            MiniplayerScope.exitDensityProvider();
        }
    }
}
