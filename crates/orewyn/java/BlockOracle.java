import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import com.mojang.authlib.GameProfile;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;
import java.util.UUID;
import java.util.stream.Collectors;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Direction;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.core.registries.Registries;
import net.minecraft.resources.Identifier;
import net.minecraft.server.level.ClientInformation;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.world.InteractionHand;
import net.minecraft.world.clock.WorldClocks;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.Items;
import net.minecraft.world.item.alchemy.PotionContents;
import net.minecraft.world.item.alchemy.Potions;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.entity.SignBlockEntity;
import net.minecraft.world.level.block.entity.SignTextSlot;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.block.state.properties.Property;
import net.minecraft.world.level.gamerules.GameRules;
import net.minecraft.world.level.levelgen.structure.BoundingBox;
import net.minecraft.world.level.material.FluidState;
import net.minecraft.world.phys.AABB;
import net.minecraft.world.phys.BlockHitResult;
import net.minecraft.world.phys.Vec3;

/**
 * Plays the block cases in vanilla: a creative player places, uses and breaks, ticks are stepped
 * and random ticks are forced. After each step it writes which blocks of the area changed. The
 * runner of the same cases is the module {@code block_cases} of the tests of the instance.
 *
 * <p>Positions of a case are relative to {@link #ORIGIN}. The layer y = -1 is stone, and the
 * player stands at (0.5, 0, -3.5).
 */
final class BlockOracle {
    private static final BlockPos ORIGIN = new BlockPos(0, 0, 0);

    private final BehaviourOracle oracle;
    private final Map<BlockPos, String> seen = new LinkedHashMap<>();
    private BoundingBox box;
    /** Properties that vanilla draws at random: recorded as the default, to stay the same. */
    private final Set<String> ignore = new HashSet<>();
    private ServerPlayer player;

    BlockOracle(BehaviourOracle oracle) {
        this.oracle = oracle;
    }

    private static BlockPos at(JsonElement e) {
        return ORIGIN.offset(BehaviourOracle.pos(e));
    }

    /** Every position that the case names, grown by two blocks, down to the floor. */
    private static BoundingBox area(JsonObject spec) {
        List<BlockPos> all = new ArrayList<>();
        for (JsonElement b : list(spec, "blocks")) {
            all.add(at(b.getAsJsonObject().get("at")));
        }
        for (JsonElement s : list(spec, "steps")) {
            for (String key : new String[] {"at", "against"}) {
                if (s.getAsJsonObject().has(key)) {
                    all.add(at(s.getAsJsonObject().get(key)));
                }
            }
        }
        BoundingBox box = new BoundingBox(all.get(0));
        for (BlockPos p : all) {
            box = BoundingBox.encapsulating(box, new BoundingBox(p));
        }
        box = box.inflatedBy(2);
        int floor = ORIGIN.getY() - 1;
        return new BoundingBox(box.minX(), floor, box.minZ(), box.maxX(), box.maxY(), box.maxZ());
    }

    private static JsonArray list(JsonObject spec, String key) {
        return spec.has(key) ? spec.getAsJsonArray(key) : new JsonArray();
    }

    private Iterable<BlockPos> positions() {
        return BlockPos.betweenClosed(
                box.minX(), box.minY(), box.minZ(), box.maxX(), box.maxY(), box.maxZ());
    }

    private void set(BlockPos pos, BlockState state) {
        // No neighbour or shape updates and no `onPlace`: exactly the stated blocks.
        oracle.level.setBlock(pos, state, 2 | 16 | 512);
    }

    private BlockState steady(BlockState state) {
        for (Property<?> property : state.getProperties()) {
            if (ignore.contains(property.getName())) {
                state = defaulted(state, property);
            }
        }
        return state;
    }

    private static <T extends Comparable<T>> BlockState defaulted(BlockState state, Property<T> p) {
        return state.setValue(p, state.getBlock().defaultBlockState().getValue(p));
    }

    /** The blocks that differ from `seen`, as `[x, y, z, state]`, and takes them as seen. */
    private JsonArray changes(boolean remember) {
        Map<String, JsonArray> out = new TreeMap<>();
        for (BlockPos p : positions()) {
            String now = BehaviourOracle.describe(steady(oracle.level.getBlockState(p)));
            if (now.equals(seen.get(p))) {
                continue;
            }
            BlockPos rel = p.subtract(ORIGIN);
            JsonArray change = new JsonArray();
            change.add(rel.getX());
            change.add(rel.getY());
            change.add(rel.getZ());
            change.add(now);
            out.put(String.format("%+05d %+05d %+05d", rel.getY(), rel.getZ(), rel.getX()), change);
            if (remember) {
                seen.put(p.immutable(), now);
            }
        }
        JsonArray changes = new JsonArray();
        out.values().forEach(changes::add);
        return changes;
    }

    private void setUp(JsonObject spec) {
        oracle.level.getGameRules().set(GameRules.RANDOM_TICK_SPEED, 0, oracle.server);
        // Fire spreads wherever it is, though the oracle's player is in no list of players.
        oracle.level.getGameRules().set(GameRules.FIRE_SPREAD_RADIUS_AROUND_PLAYER, -1, oracle.server);
        for (BlockPos p : positions()) {
            boolean floor = p.getY() < ORIGIN.getY();
            set(p, (floor ? Blocks.STONE : Blocks.AIR).defaultBlockState());
        }
        for (JsonElement b : list(spec, "blocks")) {
            JsonObject block = b.getAsJsonObject();
            set(at(block.get("at")), oracle.parse(block.get("state").getAsString()));
        }
        player = new ServerPlayer(
                oracle.server,
                oracle.level,
                new GameProfile(UUID.randomUUID(), "oracle"),
                ClientInformation.createDefault()) {
            // The player has no connection, which a sign's editor would be sent to.
            @Override
            public void openTextEdit(SignBlockEntity sign, SignTextSlot slot) {
            }

            // An operator, so that jigsaw blocks can be placed.
            @Override
            public boolean canUseGameMasterBlocks() {
                return true;
            }
        };
        player.getAbilities().instabuild = true;
        // As creative mode gives it, so that the player can eat.
        player.getAbilities().invulnerable = true;
        player.getAbilities().mayBuild = true;
        stand(0, 0);
        seen.clear();
        changes(true);
    }

    private static Vec3 cursor(JsonObject step, BlockPos against, Direction face) {
        Vec3 offset;
        if (step.has("cursor")) {
            JsonArray c = step.getAsJsonArray("cursor");
            offset = new Vec3(c.get(0).getAsDouble(), c.get(1).getAsDouble(), c.get(2).getAsDouble());
        } else {
            offset = new Vec3(
                    0.5 + face.getStepX() * 0.5, 0.5 + face.getStepY() * 0.5, 0.5 + face.getStepZ() * 0.5);
        }
        return offset.add(against.getX(), against.getY(), against.getZ());
    }

    private static float number(JsonObject step, String key) {
        return step.has(key) ? step.get(key).getAsFloat() : 0;
    }

    /** The instance refuses what a player cannot reach, so a case must not ask for it. */
    private void reach(BlockPos at) {
        if (new AABB(at).distanceToSqr(player.getEyePosition()) > 36) {
            throw new IllegalArgumentException("out of reach: " + at);
        }
    }

    private void stand(float yaw, float pitch) {
        player.snapTo(ORIGIN.getX() + 0.5, ORIGIN.getY(), ORIGIN.getZ() - 3.5, yaw, pitch);
        player.setYHeadRot(yaw);
    }

    /** The item of a step. A potion is a bottle of water. */
    private static ItemStack stack(JsonObject step) {
        var item = BuiltInRegistries.ITEM.getValue(Identifier.parse(step.get("item").getAsString()));
        return item == Items.POTION ? PotionContents.createItemStack(item, Potions.WATER) : new ItemStack(item);
    }

    /** A click with an item, or with the empty hand, on a face of a block. */
    private void use(JsonObject step) {
        BlockPos against = at(step.get("against"));
        Direction face = Direction.byName(step.get("face").getAsString());
        ItemStack stack = step.has("item") ? stack(step) : ItemStack.EMPTY;
        stand(number(step, "yaw"), number(step, "pitch"));
        player.setShiftKeyDown(step.has("sneak") && step.get("sneak").getAsBoolean());
        player.setItemInHand(InteractionHand.MAIN_HAND, stack);
        reach(against);
        player.gameMode.useItemOn(
                player,
                oracle.level,
                stack,
                InteractionHand.MAIN_HAND,
                new BlockHitResult(cursor(step, against, face), face, against, false));
    }

    /** A use of an item in the air, at what the player looks at. */
    private void useInAir(JsonObject step) {
        ItemStack stack = new ItemStack(
                BuiltInRegistries.ITEM.getValue(Identifier.parse(step.get("item").getAsString())));
        stand(number(step, "yaw"), number(step, "pitch"));
        player.setShiftKeyDown(false);
        player.setItemInHand(InteractionHand.MAIN_HAND, stack);
        player.gameMode.useItem(player, oracle.level, stack, InteractionHand.MAIN_HAND);
    }

    /** A command of the server, run at the origin of the case, so that `~` is relative to it. */
    private void command(String line) {
        var source = oracle.server.createCommandSourceStack()
                .withLevel(oracle.level)
                .withPosition(Vec3.atLowerCornerOf(ORIGIN));
        oracle.server.getCommands().performPrefixedCommand(source, line);
    }

    /** The player, on fire, is in the block for a moment. */
    private void burn(BlockPos at) {
        player.setRemainingFireTicks(100);
        player.snapTo(at.getX() + 0.5, at.getY(), at.getZ() + 0.5, 0, 0);
        player.applyEffectsFromBlocks(player.position(), player.position());
        player.clearFire();
        stand(0, 0);
    }

    private JsonElement play(JsonObject step) throws InterruptedException {
        switch (step.get("do").getAsString()) {
            case "use" -> oracle.run(() -> {
                use(step);
                return null;
            });
            case "air" -> oracle.run(() -> {
                useInAir(step);
                return null;
            });
            case "command" -> oracle.run(() -> {
                command(step.get("run").getAsString());
                return null;
            });
            case "break" -> oracle.run(() -> {
                reach(at(step.get("at")));
                return player.gameMode.destroyBlock(at(step.get("at")));
            });
            case "step" -> {
                for (int i = 0; i < step.get("ticks").getAsInt(); i++) {
                    oracle.step();
                }
            }
            case "burn" -> oracle.run(() -> {
                burn(at(step.get("at")));
                return null;
            });
            case "time" -> {
                oracle.run(() -> {
                    time(step.get("at_time").getAsLong());
                    return null;
                });
                // The environment attributes follow the clock from the next tick.
                oracle.step();
            }
            case "random" -> {
                return oracle.run(() -> random(at(step.get("at")), step.get("times").getAsInt()));
            }
            default -> throw new IllegalArgumentException(step.toString());
        }
        return oracle.run(() -> changes(true));
    }

    /** Sets the clock of the overworld. */
    private void time(long ticks) {
        var clock = oracle.level.registryAccess().lookupOrThrow(Registries.WORLD_CLOCK)
                .getOrThrow(WorldClocks.OVERWORLD);
        oracle.server.clockManager().setTotalTicks(clock, ticks);
    }

    /** Every outcome that one random tick of the block at `pos` had in `times` tries. */
    private JsonObject random(BlockPos pos, int times) {
        Map<BlockPos, BlockState> before = new LinkedHashMap<>();
        positions().forEach(p -> before.put(p.immutable(), oracle.level.getBlockState(p)));
        Map<String, JsonArray> outcomes = new TreeMap<>();
        for (int i = 0; i < times; i++) {
            // As `ServerLevel.tickChunk` does: the block, then its fluid.
            BlockState state = oracle.level.getBlockState(pos);
            if (state.isRandomlyTicking()) {
                state.randomTick(oracle.level, pos, oracle.level.getRandom());
            }
            FluidState fluid = state.getFluidState();
            if (fluid.isRandomlyTicking()) {
                fluid.randomTick(oracle.level, pos, oracle.level.getRandom());
            }
            JsonArray changed = changes(false);
            outcomes.put(changed.toString(), changed);
            before.forEach((p, s) -> {
                if (oracle.level.getBlockState(p) != s) {
                    set(p, s);
                }
            });
            oracle.level.getBlockTicks().clearArea(box);
        }
        JsonObject result = new JsonObject();
        JsonArray all = new JsonArray();
        outcomes.values().forEach(all::add);
        result.add("outcomes", all);
        return result;
    }

    void record(Path file, Path out, String version) throws IOException, InterruptedException {
        JsonObject spec = JsonParser.parseString(Files.readString(file)).getAsJsonObject();
        box = area(spec);
        ignore.clear();
        list(spec, "ignore").forEach(p -> ignore.add(p.getAsString()));
        oracle.load(box);
        // Every case starts in the morning, whatever the last one set.
        oracle.run(() -> {
            time(0);
            return null;
        });
        oracle.run(() -> {
            setUp(spec);
            return null;
        });
        List<JsonElement> steps = new ArrayList<>();
        for (JsonElement s : list(spec, "steps")) {
            steps.add(play(s.getAsJsonObject()));
        }
        write(out, version, steps);
        oracle.run(() -> {
            oracle.level.getEntitiesOfClass(Entity.class, AABB.of(box)).forEach(Entity::discard);
            positions().forEach(p -> set(p, Blocks.AIR.defaultBlockState()));
            oracle.level.getBlockTicks().clearArea(box);
            return null;
        });
    }

    /** One line for each step, so that a change reads well in a diff. */
    private static void write(Path out, String version, List<JsonElement> steps) throws IOException {
        Gson gson = new GsonBuilder().disableHtmlEscaping().create();
        String lines = steps.stream().map(s -> " " + gson.toJson(s)).collect(Collectors.joining(",\n"));
        Files.writeString(out, "{\n\"version\": \"" + version + "\",\n"
                + "\"command\": \"cargo xtask behaviour-record --accept-eula\",\n"
                + "\"steps\": [\n" + lines + "\n]\n}\n");
        System.out.println("recorded " + out.getFileName());
    }
}
