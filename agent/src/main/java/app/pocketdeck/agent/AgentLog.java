package app.pocketdeck.agent;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardOpenOption;
import java.time.Instant;

final class AgentLog {
    private static final Path FILE = Path.of(System.getProperty("java.io.tmpdir"), "pocketdeck-agent.log");

    private AgentLog() {}

    static void write(String message) {
        String line = Instant.now() + " " + message + System.lineSeparator();
        try {
            Files.writeString(FILE, line, StandardCharsets.UTF_8, StandardOpenOption.CREATE, StandardOpenOption.APPEND);
        } catch (IOException loggingIsBestEffort) {
            return;
        }
    }
}
