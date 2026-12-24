import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import net.minecraft.core.Registry;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.core.registries.Registries;
import net.minecraft.resources.Identifier;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.world.attribute.EnvironmentAttributes;
import net.minecraft.world.clock.WorldClocks;
import net.minecraft.world.entity.LivingEntity;
import net.minecraft.world.entity.ai.Brain;
import net.minecraft.world.entity.ai.memory.MemoryModuleType;
import net.minecraft.world.entity.ai.sensing.Sensor;
import net.minecraft.world.entity.ai.sensing.SensorType;
import net.minecraft.world.entity.schedule.Activity;
import net.minecraft.world.entity.monster.zombie.Zombie;
import net.minecraft.world.entity.EntityTypes;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.storage.ServerLevelData;
import net.minecraft.world.phys.Vec3;

/** The brain cases of {@link AiOracle}: scripted sensors and behaviours in vanilla's brain. */
@SuppressWarnings({"unchecked", "rawtypes"})
final class BrainCases {
    final Set<String> keep = new HashSet<>();
    final Set<String> blocked = new HashSet<>();
    final Set<String> sees = new HashSet<>();
    final Set<MemoryModuleType<?>> used = new java.util.LinkedHashSet<>();
    JsonArray log = new JsonArray();

    static <T> T named(Registry<T> registry, String name) {
        return registry.getValue(Identifier.withDefaultNamespace(name));
    }

    MemoryModuleType<?> memory(String name) {
        MemoryModuleType<?> type = named(BuiltInRegistries.MEMORY_MODULE_TYPE, name);
        used.add(type);
        return type;
    }

    static Activity activity(JsonElement name) {
        return named(BuiltInRegistries.ACTIVITY, name.getAsString());
    }

    private static Object field(Object of, String name) throws Exception {
        Field field = Brain.class.getDeclaredField(name);
        field.setAccessible(true);
        return field.get(of);
    }

    private final class Scripted extends Sensor<LivingEntity> {
        private final String name;
        private final List<String> writes = new ArrayList<>();

        Scripted(JsonObject spec) {
            super(spec.get("rate").getAsInt());
            name = spec.get("name").getAsString();
            spec.getAsJsonArray("memories").forEach(m -> writes.add(m.getAsString()));
        }

        @Override
        public Set<MemoryModuleType<?>> requires() {
            Set<MemoryModuleType<?>> types = new java.util.LinkedHashSet<>();
            writes.forEach(m -> types.add(memory(m)));
            return types;
        }

        @Override
        protected void doTick(ServerLevel level, LivingEntity body) {
            log.add("sense " + name);
            for (String write : writes) {
                Brain brain = body.getBrain();
                if (sees.contains(write)) {
                    brain.setMemory((MemoryModuleType) memory(write), Boolean.TRUE);
                } else {
                    brain.eraseMemory(memory(write));
                }
            }
        }
    }

    private Brain<LivingEntity> brain(JsonObject c) throws Exception {
        Brain<LivingEntity> brain = new Brain<>();
        brain.setCoreActivities(activities(c.getAsJsonArray("core")));
        brain.setDefaultActivity(activity(c.get("default")));
        Method register = Brain.class.getDeclaredMethod("registerMemory", MemoryModuleType.class);
        register.setAccessible(true);
        for (JsonElement m : c.getAsJsonArray("memories")) {
            register.invoke(brain, memory(m.getAsString()));
        }
        Map sensors = (Map) field(brain, "sensors");
        List<SensorType<?>> keys = BuiltInRegistries.SENSOR_TYPE.stream().toList();
        for (JsonElement e : c.getAsJsonArray("sensors")) {
            JsonObject spec = e.getAsJsonObject();
            Scripted sensor = new Scripted(spec);
            for (MemoryModuleType<?> type : sensor.requires()) {
                register.invoke(brain, type);
            }
            Field until = Sensor.class.getDeclaredField("timeToTick");
            until.setAccessible(true);
            until.setLong(sensor, spec.get("delay").getAsLong());
            sensors.put(keys.get(sensors.size()), sensor);
        }
        for (JsonElement e : c.getAsJsonArray("activities")) {
            BrainBehaviours.add(this, brain, e.getAsJsonObject());
        }
        if (c.has("schedule")) {
            brain.setSchedule(EnvironmentAttributes.VILLAGER_ACTIVITY);
        }
        brain.useDefaultActivity();
        return brain;
    }

    private static Set<Activity> activities(JsonArray names) {
        Set<Activity> all = new java.util.LinkedHashSet<>();
        names.forEach(n -> all.add(activity(n)));
        return all;
    }

    private static void fill(Set<String> set, JsonObject step, String key) {
        set.clear();
        if (step.has(key)) {
            step.getAsJsonArray(key).forEach(e -> set.add(e.getAsString()));
        }
    }

    static JsonArray run(MinecraftServer server, JsonObject c) throws Exception {
        ServerLevel level = server.overworld();
        Zombie body = new Zombie(EntityTypes.ZOMBIE, level);
        BrainCases cases = new BrainCases();
        Brain<LivingEntity> brain = cases.brain(c);
        Field slot = LivingEntity.class.getDeclaredField("brain");
        slot.setAccessible(true);
        slot.set(body, brain);
        Method levelData = Level.class.getMethod("getLevelData");
        long time = 100;
        JsonArray steps = new JsonArray();
        for (JsonElement e : c.getAsJsonArray("steps")) {
            JsonObject step = e.getAsJsonObject();
            time += step.has("after") ? step.get("after").getAsLong() : 1;
            ((ServerLevelData) levelData.invoke(level)).setGameTime(time);
            cases.log = new JsonArray();
            cases.step(server, level, body, brain, step, time);
            steps.add(cases.state(brain));
        }
        return steps;
    }

    private void step(MinecraftServer server, ServerLevel level, LivingEntity body, Brain<LivingEntity> brain,
            JsonObject step, long time) {
        fill(keep, step, "keep");
        fill(blocked, step, "blocked");
        fill(sees, step, "sees");
        if (step.has("set")) {
            for (Map.Entry<String, JsonElement> m : step.getAsJsonObject("set").entrySet()) {
                MemoryModuleType type = memory(m.getKey());
                if (m.getValue().isJsonNull()) {
                    brain.setMemory(type, Boolean.TRUE);
                } else {
                    brain.setMemoryWithExpiry(type, Boolean.TRUE, m.getValue().getAsLong());
                }
            }
        }
        if (step.has("erase")) {
            step.getAsJsonArray("erase").forEach(m -> brain.eraseMemory(memory(m.getAsString())));
        }
        if (step.has("first_valid")) {
            List<Activity> order = new ArrayList<>();
            step.getAsJsonArray("first_valid").forEach(a -> order.add(activity(a)));
            brain.setActiveActivityToFirstValid(order);
        }
        if (step.has("possible")) {
            brain.setActiveActivityIfPossible(activity(step.get("possible")));
        }
        if (step.has("schedule_at")) {
            var clocks = level.registryAccess().lookupOrThrow(Registries.WORLD_CLOCK);
            server.clockManager().setTotalTicks(clocks.getOrThrow(WorldClocks.OVERWORLD),
                    step.get("schedule_at").getAsLong());
            level.environmentAttributes().invalidateTickCache();
            brain.updateActivityFromSchedule(level.environmentAttributes(), time, Vec3.ZERO);
        }
        if (step.has("stop_all")) {
            brain.stopAll(level, body);
        } else if (!step.has("tick") || step.get("tick").getAsBoolean()) {
            brain.tick(level, body);
        }
    }

    private JsonObject state(Brain<LivingEntity> brain) {
        JsonObject state = new JsonObject();
        JsonArray active = new JsonArray();
        brain.getActiveActivities().stream().map(Activity::getName).sorted().forEach(active::add);
        state.add("active", active);
        JsonObject memories = new JsonObject();
        for (MemoryModuleType<?> type : used) {
            if (brain.hasMemoryValue(type)) {
                long left = brain.getTimeUntilExpiry(type);
                String name = BuiltInRegistries.MEMORY_MODULE_TYPE.getKey(type).getPath();
                memories.addProperty(name, left == Long.MAX_VALUE ? null : (Number) left);
            }
        }
        state.add("memories", memories);
        state.add("log", log);
        return state;
    }
}
