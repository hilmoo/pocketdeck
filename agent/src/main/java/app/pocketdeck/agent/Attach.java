package app.pocketdeck.agent;

import com.sun.tools.attach.VirtualMachine;

/** Loads the agent jar into a running JVM: {@code Attach <pid> <agent jar> <agent arguments>}. Needs a JDK that includes the jdk.attach module. */
public final class Attach {
    private Attach() {}

    public static void main(String[] arguments) throws Exception {
        VirtualMachine target = VirtualMachine.attach(arguments[0]);
        try {
            target.loadAgent(arguments[1], arguments[2]);
        } finally {
            target.detach();
        }
    }
}
