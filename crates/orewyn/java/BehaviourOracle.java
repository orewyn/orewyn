// ponytail: the server is found by reflection on its main thread, which a new version may
// rename. Upgrade path: the Fabric or GameTest entry point, when 0.4.2 extends the recorder.
import net.minecraft.world.level.block.entity.LecternBlockEntity;
import net.minecraft.world.level.block.LecternBlock;
import net.minecraft.world.item.component.WritableBookContent;
import net.minecraft.server.network.Filterable;
import java.util.Collections;
import java.lang.reflect.Method;
import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonNull;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import java.io.IOException;
import java.lang.reflect.Field;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.TreeMap;
import java.util.concurrent.atomic.AtomicReference;
import java.util.function.Supplier;
import java.util.stream.Collectors;
import java.util.stream.Stream;
import net.minecraft.world.phys.Vec3;
import net.minecraft.world.item.Items;
import net.minecraft.world.entity.vehicle.minecart.MinecartFurnace;
import net.minecraft.world.entity.EntityType;
import net.minecraft.commands.arguments.blocks.BlockStateParser;
import net.minecraft.core.BlockPos;
import net.minecraft.core.component.DataComponents;
import net.minecraft.core.Direction;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.core.registries.Registries;
import net.minecraft.resources.Identifier;
import net.minecraft.world.Container;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.EntitySpawnReason;
import net.minecraft.world.entity.EntityTypes;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.alchemy.PotionContents;
import net.minecraft.world.item.context.DirectionalPlaceContext;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.ChunkPos;
import net.minecraft.world.level.EmptyBlockGetter;
import net.minecraft.world.level.block.entity.CrafterBlockEntity;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.ButtonBlock;
import net.minecraft.world.level.block.DaylightDetectorBlock;
import net.minecraft.world.level.block.LeverBlock;
import net.minecraft.world.level.block.NoteBlock;
import net.minecraft.world.level.block.RepeaterBlock;
import net.minecraft.world.level.block.SupportType;
import net.minecraft.world.level.block.entity.ComparatorBlockEntity;
import net.minecraft.world.level.block.piston.PistonMovingBlockEntity;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.block.state.properties.Property;
import net.minecraft.world.level.levelgen.structure.BoundingBox;
import net.minecraft.world.phys.AABB;

/**
 * Runs orewyn's circuit cases in a vanilla server with the tick frozen, steps it one tick at a
 * time and writes what each watched block shows. Run by {@code cargo xtask behaviour-record}.
 *
 * <p>Arguments: the directory of the circuit cases, the directory of the block cases (played by
 * {@link BlockOracle}), further directories of circuit cases, and the version. Each directory holds {@code cases} and
 * {@code recordings}.
 */
public final class BehaviourOracle {
    private static final Direction[] DIRS = {
        Direction.DOWN, Direction.UP, Direction.NORTH, Direction.SOUTH, Direction.WEST, Direction.EAST
    };
    private static final SupportType[] SUPPORTS = {SupportType.FULL, SupportType.RIGID, SupportType.CENTER};

    final MinecraftServer server;
    final ServerLevel level;
    private final Map<String, JsonObject> facts = new TreeMap<>();
    /** The minecarts that the case summoned, in order. */
    private final List<Entity> carts = new ArrayList<>();

    private BehaviourOracle(MinecraftServer server) {
        this.server = server;
        this.level = server.overworld();
    }

    /** An oracle of which only {@link #parse} is used. */
    static BehaviourOracle parser(MinecraftServer server) {
        return new BehaviourOracle(server);
    }

    public static void main(String[] args) throws Exception {
        net.minecraft.server.Main.main(new String[] {"--nogui"});
        MinecraftServer server = server();
        try {
            while (!server.isReady()) {
                Thread.sleep(100);
            }
            BehaviourOracle oracle = new BehaviourOracle(server);
            oracle.run(() -> {
                server.tickRateManager().setFrozen(true);
                return null;
            });
            // The redstone or falling cases, then the block and transfer cases if there are any,
            // then the version.
            String version = args[args.length - 1];
            each(Path.of(args[0]), (file, out) -> oracle.record(file, out, version));
            for (int i = 2; i < args.length - 1; i++) {
                each(Path.of(args[i]), (file, out) -> oracle.record(file, out, version));
            }
            if (args.length > 2) {
                BlockOracle blocks = new BlockOracle(oracle);
                each(Path.of(args[1]), (file, out) -> blocks.record(file, out, version));
            }
        } finally {
            server.halt(false);
        }
    }

    private interface Recorder {
        void record(Path file, Path out) throws Exception;
    }

    private static void each(Path tests, Recorder recorder) throws Exception {
        try (Stream<Path> cases = Files.list(tests.resolve("cases"))) {
            for (Path file : cases.sorted().toList()) {
                recorder.record(file, tests.resolve("recordings").resolve(file.getFileName()));
            }
        }
    }

    /** The running server, from the task of its thread. */
    static MinecraftServer server() throws Exception {
        Thread thread = Thread.getAllStackTraces().keySet().stream()
                .filter(t -> t.getName().equals("Server thread"))
                .findFirst()
                .orElseThrow();
        Field holder = Thread.class.getDeclaredField("holder");
        holder.setAccessible(true);
        Object h = holder.get(thread);
        Field task = h.getClass().getDeclaredField("task");
        task.setAccessible(true);
        Object runnable = task.get(h);
        for (Field f : runnable.getClass().getDeclaredFields()) {
            f.setAccessible(true);
            if (f.get(runnable) instanceof AtomicReference<?> ref && ref.get() instanceof MinecraftServer s) {
                return s;
            }
        }
        throw new IllegalStateException("no server in the server thread");
    }

    <T> T run(Supplier<T> task) {
        return server.submit(task).join();
    }

    static BlockPos pos(JsonElement e) {
        JsonArray a = e.getAsJsonArray();
        return new BlockPos(a.get(0).getAsInt(), a.get(1).getAsInt(), a.get(2).getAsInt());
    }

    BlockState parse(String text) {
        try {
            return BlockStateParser.parseForBlock(level.registryAccess().lookupOrThrow(Registries.BLOCK), text, false)
                    .blockState();
        } catch (Exception e) {
            throw new IllegalArgumentException(text, e);
        }
    }

    private static <T extends Comparable<T>> String value(BlockState state, Property<T> p) {
        return p.getName(state.getValue(p));
    }

    static String describe(BlockState state) {
        String name = net.minecraft.core.registries.BuiltInRegistries.BLOCK.getKey(state.getBlock()).toString();
        String props = state.getProperties().stream()
                .sorted(Comparator.comparing((Property<?> p) -> p.getName()))
                .map(p -> p.getName() + "=" + value(state, p))
                .collect(Collectors.joining(","));
        return props.isEmpty() ? name : name + "[" + props + "]";
    }

    /** Places a block as a player does: dust and repeaters take their placement state. */
    private void place(BlockPos at, BlockState state) {
        if (state.is(Blocks.REDSTONE_WIRE)) {
            state = Blocks.REDSTONE_WIRE.getStateForPlacement(
                    new DirectionalPlaceContext(level, at, Direction.DOWN, ItemStack.EMPTY, Direction.UP));
        } else if (state.is(Blocks.TRIPWIRE) || state.getBlock() instanceof NoteBlock) {
            state = state.getBlock().getStateForPlacement(new DirectionalPlaceContext(
                    level, at, Direction.DOWN, ItemStack.EMPTY, Direction.UP));
        } else if (state.getBlock() instanceof RepeaterBlock repeater) {
            state = state.setValue(RepeaterBlock.LOCKED, repeater.isLocked(level, at, state));
        }
        level.setBlock(at, state, 3);
        state.getBlock().setPlacedBy(level, at, state, null, ItemStack.EMPTY);
    }

    /** What a player's click does to a daylight detector, whose method wants the player. */
    private void detectorUse(BlockState state, BlockPos at) {
        BlockState inverted = state.cycle(DaylightDetectorBlock.INVERTED);
        level.setBlock(at, inverted, 2);
        try {
            var update = DaylightDetectorBlock.class.getDeclaredMethod(
                    "updateSignalStrength", BlockState.class, Level.class, BlockPos.class);
            update.setAccessible(true);
            update.invoke(null, inverted, level, at);
        } catch (ReflectiveOperationException e) {
            throw new IllegalStateException(e);
        }
    }

    private void act(JsonObject action) {
        if (action.get("do").getAsString().equals("time")) {
            server.getCommands().performPrefixedCommand(
                    server.createCommandSourceStack(), "time set " + action.get("value").getAsLong());
            return;
        }
        BlockPos at = pos(action.get("at"));
        BlockState state = level.getBlockState(at);
        switch (action.get("do").getAsString()) {
            case "set" -> level.setBlock(at, parse(action.get("state").getAsString()), 3);
            case "place" -> place(at, parse(action.get("state").getAsString()));
            case "break" -> level.removeBlock(at, false);
            case "use" -> {
                if (state.getBlock() instanceof LeverBlock lever) {
                    lever.pull(state, level, at, null);
                } else if (state.getBlock() instanceof ButtonBlock button) {
                    button.press(state, level, at, null);
                } else if (state.getBlock() instanceof NoteBlock) {
                    // `useWithoutItem` needs a player for its statistic.
                    level.setBlock(at, state.cycle(NoteBlock.NOTE), 3);
                } else if (state.getBlock() instanceof DaylightDetectorBlock) {
                    detectorUse(state, at);
                } else {
                    throw new IllegalArgumentException("the oracle cannot use " + describe(state));
                }
            }
            case "page" -> turnPage(at, action.get("value").getAsInt());
            case "enter" -> {
                int count = action.has("count") ? action.get("count").getAsInt() : 1;
                for (int i = 0; i < count; i++) {
                    Entity stand = EntityTypes.ARMOR_STAND.create(level, EntitySpawnReason.COMMAND);
                    stand.setPos(at.getX() + 0.5, at.getY(), at.getZ() + 0.5);
                    stand.setNoGravity(true);
                    level.addFreshEntity(stand);
                }
            }
            case "land" -> {
                // Falling, so that its first tick puts it on the ground.
                Entity stand = EntityTypes.ARMOR_STAND.create(level, EntitySpawnReason.COMMAND);
                stand.setPos(at.getX() + 0.5, at.getY() + 0.9375, at.getZ() + 0.5);
                stand.setDeltaMovement(0, -0.1, 0);
                level.addFreshEntity(stand);
            }
            case "cart" -> {
                Entity cart = EntityTypes.MINECART.create(level, EntitySpawnReason.COMMAND);
                cart.setPos(at.getX() + 0.5, at.getY() + 0.0625, at.getZ() + 0.5);
                level.addFreshEntity(cart);
            }
            case "summon" -> {
                JsonArray p = action.getAsJsonArray("at");
                JsonArray m = action.getAsJsonArray("motion");
                Entity cart = summoned(action).create(level, EntitySpawnReason.COMMAND);
                cart.setPos(p.get(0).getAsDouble(), p.get(1).getAsDouble(), p.get(2).getAsDouble());
                cart.setDeltaMovement(m.get(0).getAsDouble(), m.get(1).getAsDouble(), m.get(2).getAsDouble());
                if (action.has("items")) {
                    fill((Container) cart, action.getAsJsonArray("items"));
                }
                if (action.has("stoke")) {
                    JsonArray from = action.getAsJsonArray("stoke");
                    ((MinecartFurnace) cart).addFuel(
                            new Vec3(from.get(0).getAsDouble(), from.get(1).getAsDouble(), from.get(2).getAsDouble()),
                            new ItemStack(Items.COAL));
                }
                level.addFreshEntity(cart);
                carts.add(cart);
            }
            case "explode" -> {
                // TNT that stands on the block at `at`, with the random source that the rays draw from seeded.
                level.getRandom().setSeed(action.get("seed").getAsLong());
                level.explode(null, at.getX() + 0.5, at.getY() + 0.06125, at.getZ() + 0.5,
                        action.get("radius").getAsFloat(), false, Level.ExplosionInteraction.TNT);
            }
            case "shoot" -> {
                String kind = action.has("kind") ? action.get("kind").getAsString() : "arrow";
                JsonArray p = action.getAsJsonArray("from");
                JsonArray m = action.getAsJsonArray("motion");
                Entity shot = BuiltInRegistries.ENTITY_TYPE
                        .getValue(Identifier.withDefaultNamespace(kind))
                        .create(level, EntitySpawnReason.COMMAND);
                shot.setPos(p.get(0).getAsDouble(), p.get(1).getAsDouble(), p.get(2).getAsDouble());
                shot.setDeltaMovement(m.get(0).getAsDouble(), m.get(1).getAsDouble(), m.get(2).getAsDouble());
                level.addFreshEntity(shot);
            }
            case "leave" -> level.getEntitiesOfClass(Entity.class, new AABB(at)).forEach(Entity::discard);
            default -> throw new IllegalArgumentException(action.toString());
        }
    }

    /** The type of the minecart that a summon names. */
    private static EntityType<?> summoned(JsonObject action) {
        String kind = action.has("kind") ? action.get("kind").getAsString() : "minecart";
        return BuiltInRegistries.ENTITY_TYPE.getValue(Identifier.parse(kind));
    }

    /** Puts stacks, each as slot, item, count and maybe a potion, into a container. */
    private void fill(Container container, JsonArray items) {
        for (JsonElement i : items) {
            JsonArray item = i.getAsJsonArray();
            ItemStack stack = new ItemStack(
                    BuiltInRegistries.ITEM.getValue(Identifier.parse(item.get(1).getAsString())),
                    item.get(2).getAsInt());
            if (item.size() > 3) {
                Identifier id = Identifier.parse(item.get(3).getAsString());
                var potion = BuiltInRegistries.POTION.get(id).orElseThrow();
                stack.set(DataComponents.POTION_CONTENTS, new PotionContents(potion));
            }
            container.setItem(item.get(0).getAsInt(), stack);
        }
        container.setChanged();
    }

    /** A lectern's book of {@code pages} empty pages, put there as a player does. */
    private void shelve(BlockPos at, int pages) {
        ItemStack book = new ItemStack(Items.WRITABLE_BOOK);
        book.set(DataComponents.WRITABLE_BOOK_CONTENT,
                new WritableBookContent(Collections.nCopies(pages, Filterable.passThrough(""))));
        ((LecternBlockEntity) level.getBlockEntity(at)).setBook(book);
        LecternBlock.resetBookState(null, level, at, level.getBlockState(at), true);
    }

    /** Turns a lectern's page, which a player does through the buttons of its screen. */
    private void turnPage(BlockPos at, int page) {
        try {
            Method turn = LecternBlockEntity.class.getDeclaredMethod("setPage", int.class);
            turn.setAccessible(true);
            turn.invoke(level.getBlockEntity(at), page);
        } catch (ReflectiveOperationException e) {
            throw new IllegalStateException(e);
        }
    }

    /** The stacks of the container at {@code at}, each as "slot item count". */
    private List<String> slots(BlockPos at) {
        return slots(level.getBlockEntity(at));
    }

    private static List<String> slots(Object holder) {
        List<String> slots = new ArrayList<>();
        if (holder instanceof Container container) {
            for (int i = 0; i < container.getContainerSize(); i++) {
                ItemStack stack = container.getItem(i);
                if (!stack.isEmpty()) {
                    slots.add(i + " " + BuiltInRegistries.ITEM.getKey(stack.getItem()) + " " + stack.getCount());
                }
            }
        }
        return slots;
    }

    private JsonElement observe(JsonObject watch) {
        Map.Entry<String, JsonElement> e = watch.entrySet().iterator().next();
        if (e.getKey().equals("cart")) {
            return cart(e.getValue().getAsInt());
        }
        if (e.getKey().equals("cart_slots")) {
            int index = e.getValue().getAsInt();
            return index < carts.size() ? new Gson().toJsonTree(slots(carts.get(index))) : JsonNull.INSTANCE;
        }
        BlockPos at = pos(e.getValue());
        Gson gson = new Gson();
        return switch (e.getKey()) {
            case "state" -> gson.toJsonTree(describe(level.getBlockState(at)));
            case "output" -> gson.toJsonTree(
                    level.getBlockEntity(at) instanceof ComparatorBlockEntity c ? c.getOutputSignal() : 0);
            case "slots" -> gson.toJsonTree(slots(at));
            case "signal" -> gson.toJsonTree(level.getBestNeighborSignal(at));
            case "moving" -> level.getBlockEntity(at) instanceof PistonMovingBlockEntity m
                    ? gson.toJsonTree(describe(m.getMovedState()) + " " + m.getDirection().getSerializedName()
                            + " " + String.format(Locale.ROOT, "%.1f", m.getProgress(0.0F))
                            + " extending=" + m.isExtending() + " source=" + m.isSourcePiston())
                    : JsonNull.INSTANCE;
            case "quasi" -> gson.toJsonTree(level.hasNeighborSignal(at) || level.hasNeighborSignal(at.above()));
            default -> throw new IllegalArgumentException(watch.toString());
        };
    }

    /** Position, motion and yaw of a summoned cart, or null while it is not there. */
    private JsonElement cart(int index) {
        if (index >= carts.size() || carts.get(index).isRemoved()) {
            return com.google.gson.JsonNull.INSTANCE;
        }
        Entity c = carts.get(index);
        JsonArray a = new JsonArray();
        a.add(c.getX());
        a.add(c.getY());
        a.add(c.getZ());
        a.add(c.getDeltaMovement().x);
        a.add(c.getDeltaMovement().y);
        a.add(c.getDeltaMovement().z);
        a.add(c.getYRot());
        return a;
    }

    private void note(BlockPos at) {
        BlockState s = level.getBlockState(at);
        if (s.isAir()) {
            return;
        }
        long sturdy = 0;
        for (int kind = 0; kind < 3; kind++) {
            for (int face = 0; face < 6; face++) {
                if (s.isFaceSturdy(EmptyBlockGetter.INSTANCE, BlockPos.ZERO, DIRS[face], SUPPORTS[kind])) {
                    sturdy |= 1L << (kind * 6 + face);
                }
            }
        }
        JsonObject fact = new JsonObject();
        fact.addProperty("conductor", s.isRedstoneConductor(EmptyBlockGetter.INSTANCE, BlockPos.ZERO));
        fact.addProperty("sturdy", sturdy);
        fact.addProperty("instrument", s.instrument().ordinal());
        if (s.hasAnalogOutputSignal()) {
            fact.addProperty("analog", s.getAnalogOutputSignal(level, at, Direction.NORTH));
        }
        fact.addProperty("push", s.getPistonPushReaction().name().toLowerCase(Locale.ROOT));
        fact.addProperty("fixed", s.getDestroySpeed(EmptyBlockGetter.INSTANCE, BlockPos.ZERO) == -1.0F);
        fact.addProperty("entity", s.hasBlockEntity());
        facts.put(describe(s), fact);
    }

    /** Every position that the case names, grown by two blocks. */
    private static BoundingBox area(JsonObject spec) {
        List<BlockPos> all = new ArrayList<>();
        for (JsonElement b : spec.getAsJsonArray("blocks")) {
            JsonObject block = b.getAsJsonObject();
            BlockPos at = pos(block.get("at"));
            all.add(at);
            if (block.has("count")) {
                Direction step = block.has("toward")
                        ? Direction.byName(block.get("toward").getAsString())
                        : Direction.EAST;
                all.add(at.relative(step, block.get("count").getAsInt()));
            }
        }
        spec.getAsJsonArray("actions").forEach(a -> all.add(pos(a.getAsJsonObject().get("at"))));
        BoundingBox box = new BoundingBox(all.get(0));
        for (BlockPos p : all) {
            box = BoundingBox.encapsulating(box, new BoundingBox(p));
        }
        return box.inflatedBy(2);
    }

    void step() throws InterruptedException {
        long before = run(level::getGameTime);
        run(() -> server.tickRateManager().stepGameIfPaused(1));
        while (run(level::getGameTime) == before || run(server.tickRateManager()::isSteppingForward)) {
            Thread.sleep(2);
        }
    }

    /** Loads the chunks of the area and lets them settle. */
    void load(BoundingBox box) throws InterruptedException {
        ChunkPos low = ChunkPos.containing(new BlockPos(box.minX(), 0, box.minZ()));
        ChunkPos high = ChunkPos.containing(new BlockPos(box.maxX(), 0, box.maxZ()));
        run(() -> {
            for (int x = low.x(); x <= high.x(); x++) {
                for (int z = low.z(); z <= high.z(); z++) {
                    level.setChunkForced(x, z, true);
                }
            }
            return null;
        });
        for (int i = 0; i < 5; i++) {
            step();
        }
    }

    private void record(Path file, Path out, String version) throws IOException, InterruptedException {
        JsonObject spec = JsonParser.parseString(Files.readString(file)).getAsJsonObject();
        BoundingBox box = area(spec);
        load(box);
        facts.clear();
        carts.clear();
        run(() -> {
            for (JsonElement b : spec.getAsJsonArray("blocks")) {
                JsonObject block = b.getAsJsonObject();
                BlockState state = parse(block.get("state").getAsString());
                int count = block.has("count") ? block.get("count").getAsInt() : 1;
                Direction step = block.has("toward")
                        ? Direction.byName(block.get("toward").getAsString())
                        : Direction.EAST;
                BlockPos at = pos(block.get("at"));
                for (int i = 0; i < count; i++) {
                    place(at, state);
                    if (block.has("items")) {
                        fill((Container) level.getBlockEntity(at), block.getAsJsonArray("items"));
                    }
                    if (block.has("pages")) {
                        shelve(at, block.get("pages").getAsInt());
                    }
                    if (block.has("disabled")) {
                        CrafterBlockEntity crafter = (CrafterBlockEntity) level.getBlockEntity(at);
                        for (JsonElement slot : block.getAsJsonArray("disabled")) {
                            crafter.setSlotState(slot.getAsInt(), false);
                        }
                    }
                    at = at.relative(step);
                }
            }
            return null;
        });
        JsonArray ticks = new JsonArray();
        int total = spec.get("ticks").getAsInt();
        for (int tick = 0; tick <= total; tick++) {
            if (tick > 0) {
                int now = tick - 1;
                run(() -> {
                    for (JsonElement a : spec.getAsJsonArray("actions")) {
                        if (a.getAsJsonObject().get("tick").getAsInt() == now) {
                            act(a.getAsJsonObject());
                        }
                    }
                    return null;
                });
                step();
            }
            ticks.add(run(() -> {
                BlockPos.betweenClosed(box.minX(), box.minY(), box.minZ(), box.maxX(), box.maxY(), box.maxZ()).forEach(this::note);
                JsonArray seen = new JsonArray();
                spec.getAsJsonArray("watch").forEach(w -> seen.add(observe(w.getAsJsonObject())));
                return seen;
            }));
        }
        write(out, version, ticks);
        run(() -> {
            // Twice: a cart with slots drops what it held as it goes.
            level.getEntitiesOfClass(Entity.class, AABB.of(box)).forEach(Entity::discard);
            level.getEntitiesOfClass(Entity.class, AABB.of(box)).forEach(Entity::discard);
            BlockPos.betweenClosed(box.minX(), box.minY(), box.minZ(), box.maxX(), box.maxY(), box.maxZ()).forEach(p -> level.setBlock(p, Blocks.AIR.defaultBlockState(), 2 | 16));
            level.getBlockTicks().clearArea(box);
            return null;
        });
    }

    /** One line for each tick and each fact, so that a change reads well in a diff. */
    private void write(Path out, String version, JsonArray ticks) throws IOException {
        Gson gson = new GsonBuilder().disableHtmlEscaping().create();
        StringBuilder s = new StringBuilder("{\n");
        s.append("\"version\": \"").append(version).append("\",\n");
        s.append("\"command\": \"cargo xtask behaviour-record --accept-eula\",\n");
        s.append("\"facts\": {\n");
        s.append(facts.entrySet().stream()
                .map(e -> " " + gson.toJson(e.getKey()) + ": " + gson.toJson(e.getValue()))
                .collect(Collectors.joining(",\n")));
        s.append("\n},\n\"ticks\": [\n");
        s.append(ticks.asList().stream().map(t -> " " + gson.toJson(t)).collect(Collectors.joining(",\n")));
        s.append("\n]\n}\n");
        Files.writeString(out, s);
        System.out.println("recorded " + out.getFileName());
    }
}
