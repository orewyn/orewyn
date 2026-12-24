// ponytail: the server is found as BehaviourOracle finds it, by reflection.
import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import net.minecraft.server.MinecraftServer;

/**
 * Plays each case of {@code crates/orewyn-shared/tests/ai/cases.json} on vanilla's own
 * {@code GoalSelector} and {@code Brain} and writes what they did. Run by
 * {@code cargo xtask ai-record}.
 *
 * <p>Arguments: the cases, the recording to write and the version.
 */
public final class AiOracle {
    public static void main(String[] args) throws Exception {
        net.minecraft.server.Main.main(new String[] {"--nogui"});
        MinecraftServer server = BehaviourOracle.server();
        try {
            while (!server.isReady()) {
                Thread.sleep(100);
            }
            record(server, Path.of(args[0]), Path.of(args[1]), args[2]);
        } finally {
            server.halt(false);
        }
    }

    private static void record(MinecraftServer server, Path cases, Path out, String version) throws IOException {
        server.submit(() -> server.tickRateManager().setFrozen(true)).join();
        JsonObject input = JsonParser.parseString(Files.readString(cases)).getAsJsonObject();
        JsonObject all = new JsonObject();
        all.addProperty("version", version);
        all.add("goals", each(server, input, "goals", GoalCases::run));
        all.add("brains", each(server, input, "brains", c -> BrainCases.run(server, c)));
        Gson gson = new GsonBuilder().serializeNulls().create();
        Files.writeString(out, gson.toJson(all) + "\n");
    }

    private interface Case {
        JsonArray run(JsonObject c) throws Exception;
    }

    private static JsonArray each(MinecraftServer server, JsonObject input, String kind, Case run) {
        JsonArray answers = new JsonArray();
        for (JsonElement e : input.getAsJsonArray(kind)) {
            JsonObject c = e.getAsJsonObject();
            JsonObject answer = new JsonObject();
            answer.addProperty("name", c.get("name").getAsString());
            answer.add("steps", server.submit(() -> {
                try {
                    return run.run(c);
                } catch (Exception failed) {
                    throw new IllegalStateException(c.get("name").getAsString(), failed);
                }
            }).join());
            answers.add(answer);
        }
        return answers;
    }
}
