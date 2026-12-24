// ponytail: the server is found as BehaviourOracle finds it, by reflection.
import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import java.io.IOException;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.stream.Stream;
import net.minecraft.core.BlockPos;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.resources.Identifier;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.EntitySpawnReason;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.entity.ai.attributes.Attributes;
import net.minecraft.world.entity.ai.navigation.FlyingPathNavigation;
import net.minecraft.world.entity.ai.navigation.PathNavigation;
import net.minecraft.world.entity.ai.navigation.WallClimberNavigation;
import net.minecraft.world.entity.ai.navigation.WaterBoundPathNavigation;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.pathfinder.Node;
import net.minecraft.world.level.pathfinder.PathType;

/**
 * Builds each case of {@code crates/orewyn/tests/path/cases.json} in a vanilla server, spawns the
 * mob, asks its navigation for a path and writes the blocks, the mob and the path. Run by
 * {@code cargo xtask path-record}.
 *
 * <p>Arguments: the cases, the recording to write and the version.
 */
public final class PathOracle {
    /** The box that is emptied before each case; the flat world's grass is at y = -61. */
    private static final int LOW = -16;
    private static final int HIGH = 31;
    private static final int FLOOR = -61;
    private static final int TOP = -50;
    private static final int FLAGS = 2 | 16 | 512;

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

    private static <T> T on(MinecraftServer server, java.util.function.Supplier<T> task) {
        return server.submit(task).join();
    }

    private static void record(MinecraftServer server, Path cases, Path out, String version) throws Exception {
        ServerLevel level = server.overworld();
        on(server, () -> {
            server.tickRateManager().setFrozen(true);
            for (int x = LOW >> 4; x <= HIGH >> 4; x++) {
                for (int z = LOW >> 4; z <= HIGH >> 4; z++) {
                    level.setChunkForced(x, z, true);
                }
            }
            return null;
        });
        Thread.sleep(5000);
        BehaviourOracle blocks = BehaviourOracle.parser(server);
        JsonArray answers = new JsonArray();
        for (JsonElement e : JsonParser.parseString(Files.readString(cases)).getAsJsonArray()) {
            JsonObject c = e.getAsJsonObject();
            answers.add(on(server, () -> {
                try {
                    return run(level, blocks, c);
                } catch (Exception failed) {
                    throw new IllegalStateException(c.get("name").getAsString(), failed);
                }
            }));
        }
        JsonObject all = new JsonObject();
        all.addProperty("version", version);
        all.add("cases", answers);
        write(out, all);
    }

    /** One line for each case, so a change to one shows as one line. */
    private static void write(Path out, JsonObject all) throws IOException {
        Gson gson = new GsonBuilder().disableHtmlEscaping().create();
        List<String> lines = new ArrayList<>();
        for (JsonElement c : all.getAsJsonArray("cases")) {
            lines.add(gson.toJson(c));
        }
        Files.writeString(out, "{\"version\":" + gson.toJson(all.get("version")) + ",\"cases\":[\n"
                + String.join(",\n", lines) + "\n]}\n");
    }

    private static JsonObject run(ServerLevel level, BehaviourOracle parser, JsonObject c) throws Exception {
        build(level, parser, c);
        Mob mob = spawn(level, c);
        JsonObject answer = new JsonObject();
        answer.add("name", c.get("name"));
        answer.add("blocks", changed(level));
        PathNavigation navigation = mob.getNavigation();
        answer.add("mover", mover(mob, navigation));
        List<BlockPos> targets = new ArrayList<>();
        c.getAsJsonArray("targets").forEach(t -> targets.add(BehaviourOracle.pos(t)));
        int reach = c.get("reach").getAsInt();
        answer.add("targets", c.get("targets"));
        answer.add("reach", c.get("reach"));
        // The one-block form also moves a walker's target to the surface.
        net.minecraft.world.level.pathfinder.Path path = targets.size() == 1
                ? navigation.createPath(targets.get(0), reach)
                : navigation.createPath(targets.stream(), reach);
        answer.add("path", path == null ? com.google.gson.JsonNull.INSTANCE : described(path));
        mob.discard();
        return answer;
    }

    private static void build(ServerLevel level, BehaviourOracle parser, JsonObject c) {
        BlockPos.betweenClosed(LOW, FLOOR, LOW, HIGH, TOP, HIGH).forEach(p -> level.setBlock(p,
                (p.getY() == FLOOR ? Blocks.GRASS_BLOCK : Blocks.AIR).defaultBlockState(), FLAGS));
        for (JsonElement e : c.getAsJsonArray("blocks")) {
            JsonArray fill = e.getAsJsonArray();
            BlockState state = parser.parse(fill.get(0).getAsString());
            int[] v = new int[6];
            for (int i = 0; i < 6; i++) {
                // Three numbers name one block, six a box.
                v[i] = fill.get(fill.size() == 4 ? 1 + i % 3 : 1 + i).getAsInt();
            }
            BlockPos.betweenClosed(v[0], v[1], v[2], v[3], v[4], v[5])
                    .forEach(p -> level.setBlock(p, state, FLAGS));
        }
    }

    private static Mob spawn(ServerLevel level, JsonObject c) throws Exception {
        var type = BuiltInRegistries.ENTITY_TYPE.getValue(Identifier.parse(c.get("mob").getAsString()));
        Mob mob = (Mob) type.create(level, EntitySpawnReason.COMMAND);
        JsonArray at = c.getAsJsonArray("at");
        mob.setPos(at.get(0).getAsDouble(), at.get(1).getAsDouble(), at.get(2).getAsDouble());
        mob.setNoAi(true);
        Method fluids = Entity.class.getDeclaredMethod("updateFluidInteraction");
        fluids.setAccessible(true);
        fluids.invoke(mob);
        boolean dry = !mob.isInWater();
        PathNavigation navigation = mob.getNavigation();
        mob.setOnGround(dry && !(navigation instanceof FlyingPathNavigation));
        mob.getAttribute(Attributes.FOLLOW_RANGE).setBaseValue(c.get("follow_range").getAsDouble());
        navigation.updatePathfinderMaxVisitedNodes();
        if (c.has("open_doors")) {
            navigation.setCanOpenDoors(c.get("open_doors").getAsBoolean());
        }
        if (c.has("float")) {
            navigation.setCanFloat(c.get("float").getAsBoolean());
        }
        return mob;
    }

    /** The blocks that are not those of the flat world, as runs along x. */
    private static JsonArray changed(ServerLevel level) {
        JsonArray runs = new JsonArray();
        for (int y = FLOOR; y <= TOP; y++) {
            for (int z = LOW; z <= HIGH; z++) {
                for (int x = LOW; x <= HIGH; x++) {
                    BlockState state = level.getBlockState(new BlockPos(x, y, z));
                    if (state.is(y == FLOOR ? Blocks.GRASS_BLOCK : Blocks.AIR)) {
                        continue;
                    }
                    int end = x;
                    while (end < HIGH && level.getBlockState(new BlockPos(end + 1, y, z)) == state) {
                        end++;
                    }
                    JsonArray run = new JsonArray();
                    run.add(BehaviourOracle.describe(state));
                    for (int v : new int[] {x, y, z, end}) {
                        run.add(v);
                    }
                    runs.add(run);
                    x = end;
                }
            }
        }
        return runs;
    }

    private static Object field(Class<?> owner, Object of, String name) throws Exception {
        Field f = owner.getDeclaredField(name);
        f.setAccessible(true);
        return f.get(of);
    }

    private static JsonObject mover(Mob mob, PathNavigation navigation) throws Exception {
        String mode = switch (navigation) {
            case WallClimberNavigation climb -> "climb";
            case WaterBoundPathNavigation swim -> "swim";
            case FlyingPathNavigation fly -> "fly";
            default -> "walk";
        };
        var evaluator = navigation.getNodeEvaluator();
        JsonObject m = new JsonObject();
        m.addProperty("mode", mode);
        JsonArray pos = new JsonArray();
        pos.add(mob.getX());
        pos.add(mob.getY());
        pos.add(mob.getZ());
        m.add("pos", pos);
        m.addProperty("width", mob.getBbWidth());
        m.addProperty("height", mob.getBbHeight());
        m.addProperty("step_height", mob.maxUpStep());
        m.addProperty("max_fall", mob.getMaxFallDistance());
        // The follow range, or the longer length that a mob such as the bee requires.
        Method length = PathNavigation.class.getDeclaredMethod("getMaxPathLength");
        length.setAccessible(true);
        m.addProperty("follow_range", (float) length.invoke(navigation));
        m.addProperty("on_ground", mob.onGround());
        m.addProperty("in_water", mob.isInWater());
        m.addProperty("can_float", evaluator.canFloat());
        m.addProperty("can_pass_doors", evaluator.canPassDoors());
        m.addProperty("can_open_doors", evaluator.canOpenDoors());
        m.addProperty("can_walk_over_fences", evaluator.canWalkOverFences());
        m.addProperty("can_breach", mob.getType() == net.minecraft.world.entity.EntityTypes.DOLPHIN);
        m.addProperty("visit_factor", (float) field(PathNavigation.class, navigation, "maxVisitedNodesMultiplier"));
        JsonArray malus = new JsonArray();
        for (PathType kind : PathType.values()) {
            malus.add(mob.getPathfindingMalus(kind));
        }
        m.add("malus", malus);
        return m;
    }

    private static JsonObject described(net.minecraft.world.level.pathfinder.Path path) {
        JsonObject out = new JsonObject();
        JsonArray nodes = new JsonArray();
        for (int i = 0; i < path.getNodeCount(); i++) {
            Node node = path.getNode(i);
            JsonArray n = new JsonArray();
            n.add(node.x);
            n.add(node.y);
            n.add(node.z);
            n.add(node.type.name());
            n.add(node.costMalus);
            nodes.add(n);
        }
        out.add("nodes", nodes);
        out.addProperty("reached", path.canReach());
        BlockPos target = path.getTarget();
        JsonArray t = new JsonArray();
        t.add(target.getX());
        t.add(target.getY());
        t.add(target.getZ());
        out.add("target", t);
        out.addProperty("distance", path.getDistToTarget());
        return out;
    }
}
