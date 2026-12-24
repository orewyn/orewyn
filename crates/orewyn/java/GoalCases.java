import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import java.util.EnumSet;
import java.util.HashSet;
import java.util.Locale;
import java.util.Set;
import net.minecraft.world.entity.ai.goal.Goal;
import net.minecraft.world.entity.ai.goal.GoalSelector;

/** The goal cases of {@link AiOracle}: scripted goals in vanilla's selector. */
final class GoalCases {
    private final Set<String> canUse = new HashSet<>();
    private final Set<String> canContinue = new HashSet<>();
    private JsonArray log = new JsonArray();

    private final class Scripted extends Goal {
        private final JsonObject spec;
        private final String name;

        Scripted(JsonObject spec) {
            this.spec = spec;
            this.name = spec.get("name").getAsString();
            EnumSet<Goal.Flag> flags = EnumSet.noneOf(Goal.Flag.class);
            spec.getAsJsonArray("flags").forEach(f -> flags.add(flag(f)));
            setFlags(flags);
        }

        @Override
        public boolean canUse() {
            return canUse.contains(name);
        }

        @Override
        public boolean canContinueToUse() {
            return canContinue.contains(name);
        }

        @Override
        public boolean isInterruptable() {
            return !spec.has("interruptable") || spec.get("interruptable").getAsBoolean();
        }

        @Override
        public boolean requiresUpdateEveryTick() {
            return spec.has("every_tick") && spec.get("every_tick").getAsBoolean();
        }

        @Override
        public void start() {
            log.add("start " + name);
        }

        @Override
        public void stop() {
            log.add("stop " + name);
        }

        @Override
        public void tick() {
            log.add("tick " + name);
        }
    }

    private static Goal.Flag flag(JsonElement name) {
        return Goal.Flag.valueOf(name.getAsString().toUpperCase(Locale.ROOT));
    }

    private static void fill(Set<String> set, JsonObject step, String key) {
        set.clear();
        if (step.has(key)) {
            step.getAsJsonArray(key).forEach(e -> set.add(e.getAsString()));
        }
    }

    static JsonArray run(JsonObject c) {
        GoalCases cases = new GoalCases();
        GoalSelector selector = new GoalSelector();
        for (JsonElement e : c.getAsJsonArray("goals")) {
            JsonObject spec = e.getAsJsonObject();
            selector.addGoal(spec.get("priority").getAsInt(), cases.new Scripted(spec));
        }
        JsonArray steps = new JsonArray();
        for (JsonElement e : c.getAsJsonArray("steps")) {
            JsonObject step = e.getAsJsonObject();
            fill(cases.canUse, step, "can_use");
            fill(cases.canContinue, step, "can_continue");
            if (step.has("disable")) {
                step.getAsJsonArray("disable").forEach(f -> selector.disableControlFlag(flag(f)));
            }
            if (step.has("enable")) {
                step.getAsJsonArray("enable").forEach(f -> selector.enableControlFlag(flag(f)));
            }
            cases.log = new JsonArray();
            if (!step.has("full") || step.get("full").getAsBoolean()) {
                selector.tick();
            } else {
                selector.tickRunningGoals(false);
            }
            steps.add(cases.log);
        }
        return steps;
    }
}
