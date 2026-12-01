package app.pocketdeck.agent;

import net.bytebuddy.asm.Advice;

public final class CoverAdvice {
    private CoverAdvice() {}

    @Advice.OnMethodEnter
    public static void enter(@Advice.Argument(value = 0, readOnly = false) String url) {
        url = CoverRefresh.apply(url);
    }
}
