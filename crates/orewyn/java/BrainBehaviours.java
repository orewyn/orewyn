import com.google.common.collect.ImmutableList;
import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.mojang.datafixers.util.Pair;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.world.entity.LivingEntity;
import net.minecraft.world.entity.ai.Brain;
import net.minecraft.world.entity.ai.behavior.Behavior;
import net.minecraft.world.entity.ai.behavior.BehaviorControl;
import net.minecraft.world.entity.ai.behavior.GateBehavior;
import net.minecraft.world.entity.ai.memory.MemoryModuleType;
import net.minecraft.world.entity.ai.memory.MemoryStatus;
import net.minecraft.world.entity.schedule.Activity;

/** The activities of one case of {@link BrainCases}, with their behaviours and gates. */
@SuppressWarnings({"unchecked", "rawtypes"})
final class BrainBehaviours {
    private static final class Scripted extends Behavior<LivingEntity> {
        private final BrainCases cases;
        private final String name;

        /** The activity it asks for when it starts, or null. */
        private Activity wanted;

        Scripted(BrainCases cases, String name, Map<MemoryModuleType<?>, MemoryStatus> requires, int ticks) {
            super(requires, ticks, ticks);
            this.cases = cases;
            this.name = name;
        }

        @Override
        protected boolean checkExtraStartConditions(ServerLevel level, LivingEntity body) {
            return !cases.blocked.contains(name);
        }

        @Override
        protected void start(ServerLevel level, LivingEntity body, long time) {
            cases.log.add("start " + name);
            if (wanted != null) {
                body.getBrain().setActiveActivityIfPossible(wanted);
            }
        }

        @Override
        protected boolean canStillUse(ServerLevel level, LivingEntity body, long time) {
            return cases.keep.contains(name);
        }

        @Override
        protected void tick(ServerLevel level, LivingEntity body, long time) {
            cases.log.add("tick " + name);
        }

        @Override
        protected void stop(ServerLevel level, LivingEntity body, long time) {
            cases.log.add("stop " + name);
        }
    }

    private static Map<MemoryModuleType<?>, MemoryStatus> requires(BrainCases cases, JsonObject of) {
        Map<MemoryModuleType<?>, MemoryStatus> all = new LinkedHashMap<>();
        if (of.has("requires")) {
            of.getAsJsonObject("requires").entrySet().forEach(e -> all.put(cases.memory(e.getKey()),
                    switch (e.getValue().getAsString()) {
                        case "present" -> MemoryStatus.VALUE_PRESENT;
                        case "absent" -> MemoryStatus.VALUE_ABSENT;
                        default -> MemoryStatus.REGISTERED;
                    }));
        }
        return all;
    }

    private static Set<MemoryModuleType<?>> erased(BrainCases cases, JsonObject of) {
        Set<MemoryModuleType<?>> all = new LinkedHashSet<>();
        if (of.has("erase")) {
            of.getAsJsonArray("erase").forEach(m -> all.add(cases.memory(m.getAsString())));
        }
        return all;
    }

    private static BehaviorControl<LivingEntity> control(BrainCases cases, JsonObject spec) {
        if (!spec.has("gate")) {
            int ticks = spec.has("ticks") ? spec.get("ticks").getAsInt() : 60;
            Scripted one = new Scripted(cases, spec.get("name").getAsString(), requires(cases, spec), ticks);
            if (spec.has("switch")) {
                one.wanted = BrainCases.activity(spec.get("switch"));
            }
            return one;
        }
        JsonObject gate = spec.getAsJsonObject("gate");
        List<Pair<? extends BehaviorControl<? super LivingEntity>, Integer>> children = new ArrayList<>();
        gate.getAsJsonArray("behaviours").forEach(e -> children.add(Pair.of(control(cases, e.getAsJsonObject()), 1)));
        return new GateBehavior<>(requires(cases, gate), erased(cases, gate), GateBehavior.OrderPolicy.ORDERED,
                GateBehavior.RunningPolicy.valueOf(gate.get("policy").getAsString().toUpperCase(Locale.ROOT)),
                children);
    }

    static void add(BrainCases cases, Brain<LivingEntity> brain, JsonObject spec) {
        ImmutableList.Builder<Pair<Integer, BehaviorControl<LivingEntity>>> behaviours = ImmutableList.builder();
        for (JsonElement e : spec.getAsJsonArray("behaviours")) {
            JsonObject b = e.getAsJsonObject();
            behaviours.add(Pair.of(b.get("priority").getAsInt(), control(cases, b)));
        }
        Set<Pair<MemoryModuleType<?>, MemoryStatus>> conditions = new LinkedHashSet<>();
        requires(cases, spec).forEach((memory, status) -> conditions.add(Pair.of(memory, status)));
        brain.addActivity(BrainCases.activity(spec.get("name")), (ImmutableList) behaviours.build(), conditions,
                erased(cases, spec));
    }
}
