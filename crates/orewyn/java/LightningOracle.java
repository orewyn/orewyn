// ponytail: the server is found as BehaviourOracle finds it; its upgrade path applies here too.
import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import java.io.IOException;
import java.lang.reflect.Method;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.stream.Stream;
import net.minecraft.core.BlockPos;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.resources.Identifier;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.world.Difficulty;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.EntitySpawnReason;
import net.minecraft.world.entity.EntityTypes;
import net.minecraft.world.entity.LightningBolt;
import net.minecraft.world.entity.LivingEntity;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.entity.animal.cow.MushroomCow;
import net.minecraft.world.entity.animal.equine.SkeletonHorse;
import net.minecraft.world.entity.animal.equine.SkeletonTrapGoal;
import net.minecraft.world.entity.item.ItemEntity;
import net.minecraft.world.entity.monster.Creeper;
import net.minecraft.world.level.gamerules.GameRules;
import net.minecraft.world.level.levelgen.structure.BoundingBox;
import net.minecraft.world.phys.AABB;
import net.minecraft.world.phys.Vec3;

/**
 * Strikes lightning in a vanilla server with the tick frozen and writes what it left: the
 * watched blocks, the entities around and the health of the mobs. It also asks vanilla where
 * a strike aimed at a column lands. Run by {@code cargo xtask lightning-record}.
 *
 * <p>Arguments: the directory of the cases, the directory of the recordings and the version.
 */
public final class LightningOracle {
    /** How far around the strike entities are told. */
    private static final double AROUND = 10.0;
    /** The tick after the strike at which entities are told, and by which a bolt is over. */
    private static final int ENTITIES_AT = 5;
    private static final int OVER = 40;

    private final MinecraftServer server;
    private final ServerLevel level;
    private final BehaviourOracle oracle;

    private LightningOracle(MinecraftServer server) {
        this.server = server;
        this.level = server.overworld();
        this.oracle = BehaviourOracle.parser(server);
    }

    public static void main(String[] args) throws Exception {
        net.minecraft.server.Main.main(new String[] {"--nogui"});
        MinecraftServer server = BehaviourOracle.server();
        try {
            while (!server.isReady()) {
                Thread.sleep(100);
            }
            LightningOracle lightning = new LightningOracle(server);
            lightning.oracle.run(() -> {
                server.tickRateManager().setFrozen(true);
                return null;
            });
            try (Stream<Path> cases = Files.list(Path.of(args[0]))) {
                for (Path file : cases.sorted().toList()) {
                    lightning.record(file, Path.of(args[1]).resolve(file.getFileName()), args[2]);
                }
            }
        } finally {
            server.halt(false);
        }
    }

    private void record(Path file, Path out, String version) throws IOException, InterruptedException {
        JsonArray specs = JsonParser.parseString(Files.readString(file)).getAsJsonArray();
        JsonArray cases = new JsonArray();
        for (JsonElement e : specs) {
            JsonObject spec = e.getAsJsonObject();
            JsonObject result = spec.has("from") ? target(spec) : strike(spec);
            result.addProperty("name", spec.get("name").getAsString());
            cases.add(result);
        }
        JsonObject recording = new JsonObject();
        recording.addProperty("version", version);
        recording.addProperty("command", "cargo xtask lightning-record --accept-eula");
        recording.add("cases", cases);
        Files.writeString(out, new GsonBuilder().setPrettyPrinting().create().toJson(recording) + "\n");
    }

    private static Vec3 bottom(BlockPos at) {
        return Vec3.atBottomCenterOf(at);
    }

    /** Loads the area of a case and places its blocks. */
    private void build(JsonObject spec, BlockPos center) throws InterruptedException {
        BoundingBox box = new BoundingBox(center).inflatedBy((int) AROUND);
        for (JsonElement b : spec.getAsJsonArray("blocks")) {
            BlockPos at = BehaviourOracle.pos(b.getAsJsonObject().get("at"));
            box = BoundingBox.encapsulating(box, new BoundingBox(at));
        }
        oracle.load(box);
        oracle.run(() -> {
            for (JsonElement b : spec.getAsJsonArray("blocks")) {
                JsonObject block = b.getAsJsonObject();
                BlockPos at = BehaviourOracle.pos(block.get("at"));
                level.setBlock(at, oracle.parse(block.get("state").getAsString()), 3);
            }
            return null;
        });
    }

    /** Where a strike that aims at a column lands, as the block of the bolt. */
    private JsonObject target(JsonObject spec) throws InterruptedException {
        BlockPos from = BehaviourOracle.pos(spec.get("from"));
        build(spec, from);
        oracle.step();
        return oracle.run(() -> {
            try {
                Method find = ServerLevel.class.getDeclaredMethod("findLightningTargetAround", BlockPos.class);
                find.setAccessible(true);
                BlockPos at = (BlockPos) find.invoke(level, from);
                JsonObject result = new JsonObject();
                result.add("target", new Gson().toJsonTree(new int[] {at.getX(), at.getY(), at.getZ()}));
                return result;
            } catch (ReflectiveOperationException e) {
                throw new IllegalStateException(e);
            }
        });
    }

    private Entity spawn(String type, Vec3 at) {
        var kind = BuiltInRegistries.ENTITY_TYPE.getValue(Identifier.withDefaultNamespace(type));
        Entity entity = kind.create(level, EntitySpawnReason.COMMAND);
        entity.snapTo(at);
        if (entity instanceof Mob mob) {
            mob.setNoAi(true);
            mob.setPersistenceRequired();
        }
        level.addFreshEntity(entity);
        return entity;
    }

    private void summonBolt(Vec3 at) {
        LightningBolt bolt = EntityTypes.LIGHTNING_BOLT.create(level, EntitySpawnReason.COMMAND);
        bolt.snapTo(at);
        level.addFreshEntity(bolt);
    }

    private JsonObject strike(JsonObject spec) throws InterruptedException {
        BlockPos strike = BehaviourOracle.pos(spec.get("strike"));
        Difficulty difficulty = Difficulty.byName(spec.get("difficulty").getAsString());
        oracle.run(() -> {
            server.setDifficulty(difficulty, true);
            // No player is by, so a case that wants fire lets it spread without one.
            level.getGameRules().set(GameRules.FIRE_SPREAD_RADIUS_AROUND_PLAYER, spec.has("fire") ? -1 : 0, server);
            return null;
        });
        build(spec, strike);
        oracle.run(() -> {
            for (JsonElement m : spec.getAsJsonArray("entities")) {
                JsonObject mob = m.getAsJsonObject();
                BlockPos at = BehaviourOracle.pos(mob.get("at"));
                String type = mob.get("type").getAsString();
                if (type.equals("item")) {
                    ItemEntity item = new ItemEntity(level, at.getX() + 0.5, at.getY(), at.getZ() + 0.5,
                            net.minecraft.world.item.Items.STONE.getDefaultInstance(), 0, 0, 0);
                    level.addFreshEntity(item);
                } else {
                    spawn(type, bottom(at));
                }
            }
            return null;
        });
        oracle.step();
        oracle.run(() -> {
            if (spec.has("spring")) {
                SkeletonHorse horse = (SkeletonHorse) spawn("skeleton_horse", bottom(strike));
                horse.setTrap(true);
                new SkeletonTrapGoal(horse).tick();
            } else {
                summonBolt(bottom(strike));
            }
            return null;
        });
        JsonArray at = new JsonArray();
        int tick = 0;
        for (JsonElement t : spec.getAsJsonArray("watch_ticks")) {
            while (tick < t.getAsInt()) {
                oracle.step();
                tick++;
            }
            at.add(oracle.run(() -> states(spec)));
        }
        // Entities are told at a tick by which every flash's first blow has landed and no
        // second one can yet.
        while (tick < ENTITIES_AT) {
            oracle.step();
            tick++;
        }
        JsonElement entities = oracle.run(() -> entities(spec, strike));
        while (tick < OVER) {
            oracle.step();
            tick++;
        }
        JsonObject result = new JsonObject();
        result.add("blocks", at);
        result.add("entities", entities);
        oracle.run(() -> {
            clear(spec, strike);
            return null;
        });
        oracle.step();
        return result;
    }

    private JsonArray states(JsonObject spec) {
        JsonArray states = new JsonArray();
        for (JsonElement w : spec.getAsJsonArray("watch")) {
            states.add(BehaviourOracle.describe(level.getBlockState(BehaviourOracle.pos(w))));
        }
        return states;
    }

    private List<Entity> around(BlockPos strike) {
        return level.getEntitiesOfClass(Entity.class, new AABB(strike).inflate(AROUND),
                e -> e.isAlive() && !(e instanceof LightningBolt));
    }

    private static String id(Entity e) {
        return BuiltInRegistries.ENTITY_TYPE.getKey(e.getType()).getPath();
    }

    private JsonElement entities(JsonObject spec, BlockPos strike) {
        List<String> found = new ArrayList<>();
        for (Entity e : around(strike)) {
            StringBuilder told = new StringBuilder(id(e));
            if (e instanceof ItemEntity item) {
                told.append(' ').append(BuiltInRegistries.ITEM.getKey(item.getItem().getItem()).getPath());
            }
            if (e instanceof Creeper creeper && creeper.isPowered()) {
                told.append(" powered");
            }
            if (e instanceof MushroomCow cow) {
                told.append(' ').append(cow.getVariant().getSerializedName());
            }
            if (e instanceof LivingEntity living && id(e).equals("cow")) {
                told.append(" lost ").append(Math.round(living.getMaxHealth() - living.getHealth()));
            }
            if (!e.getPassengers().isEmpty()) {
                told.append(" ridden by ").append(id(e.getPassengers().get(0)));
            }
            found.add(told.toString());
        }
        Collections.sort(found);
        return new Gson().toJsonTree(found);
    }

    /** Takes away what a case built and what came of it. */
    private void clear(JsonObject spec, BlockPos strike) {
        around(strike).forEach(Entity::discard);
        BlockPos.betweenClosed(strike.offset(-3, -3, -3), strike.offset(3, 3, 3))
                .forEach(p -> {
                    if (level.getBlockState(p).is(net.minecraft.world.level.block.Blocks.FIRE)) {
                        level.removeBlock(p, false);
                    }
                });
        for (JsonElement b : spec.getAsJsonArray("blocks")) {
            level.removeBlock(BehaviourOracle.pos(b.getAsJsonObject().get("at")), false);
        }
    }
}
