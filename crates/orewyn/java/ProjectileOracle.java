// The server is found as BehaviourOracle finds it; see there.
import com.google.gson.Gson;
import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.stream.Collectors;
import java.util.stream.Stream;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Direction;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.resources.Identifier;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.LivingEntity;
import net.minecraft.world.entity.projectile.throwableitemprojectile.ThrowableItemProjectile;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.alchemy.PotionContents;
import net.minecraft.world.entity.EntitySpawnReason;
import net.minecraft.world.entity.EntityTypes;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.levelgen.structure.BoundingBox;
import net.minecraft.world.phys.AABB;
import net.minecraft.world.phys.Vec3;

/**
 * Throws the projectiles of orewyn's cases in a vanilla server with the tick frozen, steps it one
 * tick at a time and writes where each one is. Run by {@code cargo xtask projectile-record}.
 *
 * <p>Arguments: the directory of the cases, the directory of the recordings and the version.
 */
public final class ProjectileOracle {
    public static void main(String[] args) throws Exception {
        net.minecraft.server.Main.main(new String[] {"--nogui"});
        var server = BehaviourOracle.server();
        try {
            while (!server.isReady()) {
                Thread.sleep(100);
            }
            BehaviourOracle oracle = BehaviourOracle.parser(server);
            oracle.run(() -> {
                server.tickRateManager().setFrozen(true);
                return null;
            });
            try (Stream<Path> cases = Files.list(Path.of(args[0]))) {
                for (Path file : cases.sorted().toList()) {
                    record(oracle, file, Path.of(args[1]).resolve(file.getFileName()), args[2]);
                }
            }
        } finally {
            server.halt(false);
        }
    }

    private static Vec3 vec(JsonElement e) {
        JsonArray a = e.getAsJsonArray();
        return new Vec3(a.get(0).getAsDouble(), a.get(1).getAsDouble(), a.get(2).getAsDouble());
    }

    private static void record(BehaviourOracle oracle, Path file, Path out, String version)
            throws IOException, InterruptedException {
        JsonObject spec = JsonParser.parseString(Files.readString(file)).getAsJsonObject();
        JsonArray bounds = spec.getAsJsonArray("area");
        BlockPos low = BehaviourOracle.pos(bounds.get(0));
        BlockPos high = BehaviourOracle.pos(bounds.get(1));
        BoundingBox box = BoundingBox.fromCorners(low, high);
        oracle.load(box);
        var level = oracle.level;
        List<Entity> thrown = new ArrayList<>();
        oracle.run(() -> {
            for (JsonElement b : spec.getAsJsonArray("blocks")) {
                JsonObject block = b.getAsJsonObject();
                BlockPos.betweenClosed(BehaviourOracle.pos(block.get("from")), BehaviourOracle.pos(block.get("to")))
                        .forEach(p -> level.setBlock(p, oracle.parse(block.get("state").getAsString()), 2 | 16));
            }
            for (JsonElement t : spec.getAsJsonArray("targets")) {
                Entity stand = EntityTypes.ARMOR_STAND.create(level, EntitySpawnReason.COMMAND);
                stand.setPos(vec(t));
                stand.setNoGravity(true);
                level.addFreshEntity(stand);
            }
            for (JsonElement t : spec.getAsJsonArray("throws")) {
                JsonObject shot = t.getAsJsonObject();
                var type = BuiltInRegistries.ENTITY_TYPE.getValue(
                        Identifier.withDefaultNamespace(shot.get("kind").getAsString()));
                Entity entity = type.create(level, EntitySpawnReason.COMMAND);
                entity.setPos(vec(shot.get("position")));
                entity.setDeltaMovement(vec(shot.get("velocity")));
                level.addFreshEntity(entity);
                thrown.add(entity);
            }
            return null;
        });
        if (spec.has("splashes")) {
            splashes(oracle, spec, out, version);
            clear(oracle, box, low, high);
            return;
        }
        List<JsonArray> flights = new ArrayList<>();
        thrown.forEach(t -> flights.add(new JsonArray()));
        boolean[] done = new boolean[thrown.size()];
        for (int tick = 0; tick < spec.get("ticks").getAsInt(); tick++) {
            oracle.step();
            oracle.run(() -> {
                for (int i = 0; i < thrown.size(); i++) {
                    if (done[i]) {
                        continue;
                    }
                    Entity e = thrown.get(i);
                    Vec3 p = e.position();
                    Vec3 v = e.getDeltaMovement();
                    JsonArray at = new JsonArray();
                    for (double d : new double[] {p.x, p.y, p.z}) {
                        at.add(d);
                    }
                    done[i] = e.isRemoved();
                    // What ended has a place but no velocity that anyone sees.
                    if (!done[i]) {
                        at.add(v.x);
                        at.add(v.y);
                        at.add(v.z);
                    }
                    flights.get(i).add(at);
                }
                return null;
            });
        }
        clear(oracle, box, low, high);
        Gson gson = new Gson();
        String body = flights.stream()
                .map(f -> "[\n" + f.asList().stream().map(t -> " " + gson.toJson(t)).collect(Collectors.joining(",\n")) + "\n]")
                .collect(Collectors.joining(",\n"));
        Files.writeString(out, "{\n\"version\": \"" + version + "\",\n\"command\": \"cargo xtask projectile-record --accept-eula\",\n\"flights\": [\n" + body + "\n]\n}\n");
        System.out.println("recorded " + out.getFileName());
    }

    private static void clear(BehaviourOracle oracle, BoundingBox box, BlockPos low, BlockPos high)
            throws InterruptedException {
        var level = oracle.level;
        oracle.run(() -> {
            level.getEntitiesOfClass(Entity.class, AABB.of(box)).forEach(Entity::discard);
            BlockPos.betweenClosed(low, high)
                    .forEach(p -> level.setBlock(p, Blocks.AIR.defaultBlockState(), 2 | 16));
            return null;
        });
    }

    /**
     * Throws each potion at a pig and writes where it burst, how long it had flown and the
     * effects the pig got first, one potion at a time.
     */
    private static void splashes(BehaviourOracle oracle, JsonObject spec, Path out, String version)
            throws IOException, InterruptedException {
        var level = oracle.level;
        Gson gson = new Gson();
        List<String> results = new ArrayList<>();
        for (JsonElement t : spec.getAsJsonArray("splashes")) {
            JsonObject shot = t.getAsJsonObject();
            Entity[] made = new Entity[2];
            oracle.run(() -> {
                var pig = EntityTypes.PIG.create(level, EntitySpawnReason.COMMAND);
                pig.setPos(vec(shot.get("target")));
                pig.setNoAi(true);
                level.addFreshEntity(pig);
                var item = BuiltInRegistries.ITEM.getValue(
                        Identifier.withDefaultNamespace(shot.get("item").getAsString()));
                var potion = BuiltInRegistries.POTION.get(
                        Identifier.withDefaultNamespace(shot.get("potion").getAsString())).orElseThrow();
                ItemStack stack = PotionContents.createItemStack(item, potion);
                var type = BuiltInRegistries.ENTITY_TYPE.getValue(
                        Identifier.withDefaultNamespace(shot.get("item").getAsString()));
                var thrown = (ThrowableItemProjectile) type.create(level, EntitySpawnReason.COMMAND);
                thrown.setItem(stack);
                thrown.setPos(vec(shot.get("position")));
                thrown.setDeltaMovement(vec(shot.get("velocity")));
                level.addFreshEntity(thrown);
                made[0] = pig;
                made[1] = thrown;
                return null;
            });
            JsonObject result = new JsonObject();
            for (int tick = 0; tick < spec.get("ticks").getAsInt() && !result.has("effects"); tick++) {
                oracle.step();
                oracle.run(() -> {
                    var pig = (LivingEntity) made[0];
                    Entity thrown = made[1];
                    if (thrown.isRemoved() && !result.has("burst")) {
                        Vec3 p = thrown.position();
                        JsonArray at = new JsonArray();
                        at.add(p.x);
                        at.add(p.y);
                        at.add(p.z);
                        result.add("burst", at);
                        result.addProperty("flown", thrown.tickCount);
                    }
                    boolean hurt = pig.getHealth() < pig.getMaxHealth();
                    if (!pig.getActiveEffects().isEmpty() || hurt) {
                        JsonArray effects = new JsonArray();
                        pig.getActiveEffects().stream()
                                .sorted(java.util.Comparator.comparing(e -> e.getEffect().getRegisteredName()))
                                .forEach(e -> {
                                    JsonObject effect = new JsonObject();
                                    effect.addProperty("id", e.getEffect().getRegisteredName());
                                    effect.addProperty("amplifier", e.getAmplifier());
                                    effect.addProperty("duration", e.getDuration());
                                    effects.add(effect);
                                });
                        result.add("effects", effects);
                        result.addProperty("damage", pig.getMaxHealth() - pig.getHealth());
                    }
                    return null;
                });
            }
            results.add(gson.toJson(result));
            oracle.run(() -> {
                level.getEntitiesOfClass(Entity.class, new AABB(0, 90, 90, 64, 120, 150)).forEach(Entity::discard);
                return null;
            });
            oracle.step();
        }
        Files.writeString(out, "{\n\"version\": \"" + version + "\",\n\"command\": \"cargo xtask projectile-record --accept-eula\",\n\"splashes\": [\n "
                + String.join(",\n ", results) + "\n]\n}\n");
        System.out.println("recorded " + out.getFileName());
    }
}
