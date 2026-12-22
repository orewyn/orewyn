import java.io.InputStream;
import java.lang.reflect.InvocationHandler;
import java.lang.reflect.Proxy;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.function.Predicate;
import java.util.stream.Stream;
import com.mojang.serialization.JsonOps;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Direction;
import net.minecraft.core.HolderLookup;
import net.minecraft.resources.RegistryDataLoader;
import net.minecraft.core.RegistryAccess;
import net.minecraft.core.Registry;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.nbt.NbtAccounter;
import net.minecraft.nbt.NbtIo;
import net.minecraft.resources.RegistryOps;
import net.minecraft.server.packs.PackType;
import net.minecraft.server.packs.repository.ServerPacksSource;
import net.minecraft.server.packs.resources.MultiPackResourceManager;
import net.minecraft.tags.TagLoader;
import net.minecraft.util.RandomSource;
import net.minecraft.world.level.LevelHeightAccessor;
import net.minecraft.world.level.LevelReader;
import net.minecraft.world.level.ServerLevelAccessor;
import net.minecraft.world.level.WorldGenLevel;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.Rotation;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.blockscan.BlockMatcher;
import net.minecraft.world.level.chunk.ChunkAccess;
import net.minecraft.world.level.chunk.ChunkGenerator;
import net.minecraft.world.level.chunk.ProtoChunk;
import net.minecraft.world.level.levelgen.DebugLevelSource;
import net.minecraft.world.level.levelgen.Heightmap;
import net.minecraft.world.level.material.FluidState;
import net.minecraft.world.level.levelgen.WorldgenRandom;
import net.minecraft.world.level.levelgen.XoroshiroRandomSource;
import net.minecraft.world.level.levelgen.feature.CrevasseFeature;
import net.minecraft.world.level.levelgen.feature.Feature;
import net.minecraft.world.level.levelgen.structure.BoundingBox;
import net.minecraft.world.level.levelgen.structure.templatesystem.StructurePlaceSettings;
import net.minecraft.world.level.levelgen.structure.templatesystem.StructureProcessorList;
import net.minecraft.world.level.levelgen.structure.templatesystem.StructureTemplate;
import net.minecraft.world.level.levelgen.structure.templatesystem.StructureProcessorType;

/**
 * Prints hashes of what the `crevasse`, `fossil`, `template` and `sculk_patch` features leave in synthetic
 * worlds. The template glue of `TemplateFeature.place` and `FossilFeature.place` is repeated here
 * because those reach the templates through a running server; the placement is vanilla's.
 */
@SuppressWarnings("unchecked")
public class CarvedFeatureReference {
    static final Map<BlockPos, BlockState> blocks = new HashMap<>();
    static String scene;
    static RegistryAccess registries;
    /** The worldgen registries, which configured features refer to by name. */
    static HolderLookup.Provider worldgen;

    /** The untouched world of a scene; `tests` in Rust build the same one. */
    static BlockState base(int x, int y, int z) {
        int mix = Math.floorMod(x * 31 + y * 17 + z * 11, 97);
        int other = Math.floorMod(x * 13 + y * 29 + z * 23, 89);
        if (scene.equals("cave") && y >= 58 && y <= 63 && Math.floorMod(x + z, 7) != 0) {
            return mix == 0 ? Blocks.WATER.defaultBlockState() : Blocks.AIR.defaultBlockState();
        }
        if (scene.equals("reef")) {
            return y > 63 ? Blocks.AIR.defaultBlockState()
                : y > 52 + ((x >> 2) + (z >> 2) & 1) ? Blocks.WATER.defaultBlockState() : Blocks.SAND.defaultBlockState();
        }
        int top = scene.equals("ice") ? 90 + ((x >> 2) + (z >> 3) & 3) : 63;
        if (y > top) return Blocks.AIR.defaultBlockState();
        if (mix == 0) return Blocks.WATER.defaultBlockState();
        if (other == 0) return Blocks.AIR.defaultBlockState();
        return switch (scene) {
            case "ice" -> Blocks.PACKED_ICE.defaultBlockState();
            case "sand" -> Blocks.SAND.defaultBlockState();
            case "cave" -> y > 60 ? Blocks.STONE.defaultBlockState() : Blocks.DEEPSLATE.defaultBlockState();
            default -> Blocks.STONE.defaultBlockState();
        };
    }

    static BlockState get(BlockPos pos) {
        BlockState set = blocks.get(pos);
        return set != null ? set : base(pos.getX(), pos.getY(), pos.getZ());
    }

    /** `findBlocksIn` without chunk sections: the sculk spreader counts growths with it. */
    static final class Matcher extends BlockMatcher {
        private final BlockPos from;
        private final BlockPos to;

        Matcher(LevelReader level, BlockPos from, BlockPos to) {
            super(level);
            this.from = from;
            this.to = to;
        }

        @Override
        public boolean atLeastMatched(int n) {
            long found = BlockPos.betweenClosedStream(from, to).filter(p -> statePredicate.test(get(p))).count();
            return found >= n;
        }

        @Override
        protected boolean anyMatched(java.util.function.Predicate<BlockState> test) {
            return BlockPos.betweenClosedStream(from, to).anyMatch(p -> test.test(get(p)));
        }

        @Override
        public void forEach(java.util.function.BiConsumer<BlockPos, BlockState> consumer) {
            throw new UnsupportedOperationException("forEach");
        }

        @Override
        public boolean forEachUntil(net.minecraft.world.level.blockscan.BlockStateConsumer consumer) {
            throw new UnsupportedOperationException("forEachUntil");
        }
    }

    /** Takes the post-processing marks of the sculk veins. */
    static final ProtoChunk chunk = markSink();

    static ProtoChunk markSink() {
        try {
            var unsafeField = sun.misc.Unsafe.class.getDeclaredField("theUnsafe");
            unsafeField.setAccessible(true);
            var unsafe = (sun.misc.Unsafe) unsafeField.get(null);
            var sink = (ProtoChunk) unsafe.allocateInstance(ProtoChunk.class);
            for (var field : ChunkAccess.class.getDeclaredFields()) {
                if (field.getName().equals("postProcessing")) {
                    unsafe.putObject(sink, unsafe.objectFieldOffset(field), new it.unimi.dsi.fastutil.shorts.ShortList[24]);
                } else if (field.getName().equals("levelHeightAccessor")) {
                    unsafe.putObject(sink, unsafe.objectFieldOffset(field), LevelHeightAccessor.create(-64, 384));
                }
            }
            return sink;
        } catch (ReflectiveOperationException e) {
            throw new AssertionError(e);
        }
    }

    static <T> T level(Class<T> type) {
        InvocationHandler handler = (proxy, method, args) -> switch (method.getName()) {
            case "getBlockState" -> get((BlockPos) args[0]);
            case "getFluidState" -> get((BlockPos) args[0]).getFluidState();
            case "setBlock" -> {
                blocks.put(((BlockPos) args[0]).immutable(), (BlockState) args[1]);
                yield true;
            }
            case "getMinY" -> -64;
            case "getChunk" -> chunk;
            case "isStateAtPosition" -> ((Predicate<BlockState>) args[1]).test(get((BlockPos) args[0]));
            case "isFluidAtPosition" -> ((Predicate<FluidState>) args[1]).test(get((BlockPos) args[0]).getFluidState());
            case "registryAccess" -> registries;
            case "findBlocksIn" -> new Matcher((LevelReader) proxy, (BlockPos) args[0], (BlockPos) args[1]);
            case "getHeight" -> args == null ? 384 : height((int) args[1], (int) args[2]);
            case "getBlockEntity" -> java.util.Optional.class.isAssignableFrom(method.getReturnType())
                ? java.util.Optional.empty() : null;
            case "getRandom" -> RandomSource.create(0);
            case "scheduleTick", "updateNeighborsAt", "playSound", "levelEvent", "gameEvent" -> null;
            default -> {
                if (method.isDefault()) yield InvocationHandler.invokeDefault(proxy, method, args);
                throw new UnsupportedOperationException(method.getName());
            }
        };
        return type.cast(Proxy.newProxyInstance(type.getClassLoader(), new Class<?>[] {type}, handler));
    }

    static int height(int x, int z) {
        for (int y = 319; y >= -64; y--) {
            if (Heightmap.Types.OCEAN_FLOOR_WG.isOpaque().test(get(new BlockPos(x, y, z)))) return y + 1;
        }
        return -64;
    }

    static long hash() {
        long h = 0;
        for (int x = -16; x <= 31; x++)
            for (int y = 20; y <= 110; y++)
                for (int z = -16; z <= 31; z++)
                    h = h * 31 + Block.getId(get(new BlockPos(x, y, z)));
        return h;
    }

    static StructureTemplate template(String id) throws Exception {
        try (InputStream in = CarvedFeatureReference.class.getResourceAsStream(
                "/data/minecraft/structure/" + id + ".nbt")) {
            return StructureTemplate.load(
                BuiltInRegistries.BLOCK, NbtIo.readCompressed(in, NbtAccounter.unlimitedHeap()));
        }
    }

    static StructureProcessorList processors(String id) throws Exception {
        try (InputStream in = CarvedFeatureReference.class.getResourceAsStream(
                "/data/minecraft/worldgen/processor_list/" + id + ".json")) {
            var json = com.google.gson.JsonParser.parseReader(new java.io.InputStreamReader(in));
            return StructureProcessorType.DIRECT_CODEC
                .parse(RegistryOps.create(JsonOps.INSTANCE, registries), json).getOrThrow();
        }
    }

    static void print(String name, long seed, boolean placed, WorldgenRandom random) {
        net.minecraft.server.Bootstrap.realStdoutPrintln(
            name + " " + seed + " " + placed + " " + hash() + " " + random.nextLong());
    }

    static void templated(String id, long seed) throws Exception {
        scene = id.startsWith("desert") ? "sand" : "stone";
        blocks.clear();
        var random = new WorldgenRandom(new XoroshiroRandomSource(seed));
        BlockPos origin = new BlockPos(8, scene.equals("sand") ? 62 : 58, 8);
        random.nextInt(1);
        Rotation rotation = Rotation.values()[random.nextInt(4)];
        StructureTemplate t = template(id);
        BlockPos pos = origin
            .offset(rotation.rotate(Direction.WEST).getUnitVec3i().multiply(t.getSize().getX() / 2))
            .offset(rotation.rotate(Direction.NORTH).getUnitVec3i().multiply(t.getSize().getZ() / 2));
        var settings = new StructurePlaceSettings().setRotation(rotation).setRandom(random);
        boolean placed = t.placeInWorld(level(ServerLevelAccessor.class), pos, pos, settings, random, 3);
        print("template:" + id, seed, placed, random);
    }

    static void fossil(String overlayRules, long seed) throws Exception {
        scene = "stone";
        blocks.clear();
        var level = level(WorldGenLevel.class);
        var random = new WorldgenRandom(new XoroshiroRandomSource(seed));
        BlockPos origin = new BlockPos(8, 64, 8);
        Rotation rotation = Rotation.getRandom(random);
        String[] names = {"spine_1", "spine_2", "spine_3", "spine_4", "skull_1", "skull_2", "skull_3", "skull_4"};
        String name = names[random.nextInt(names.length)];
        StructureTemplate base = template("fossil/" + name);
        StructureTemplate overlay = template("fossil/" + name + "_coal");
        var bounds = new BoundingBox(-16, -64, -16, 31, 319, 31);
        var settings = new StructurePlaceSettings().setRotation(rotation).setBoundingBox(bounds).setRandom(random);
        var size = base.getSize(rotation);
        BlockPos low = origin.offset(-size.getX() / 2, 0, -size.getZ() / 2);
        int surface = origin.getY();
        for (int x = 0; x < size.getX(); x++)
            for (int z = 0; z < size.getZ(); z++)
                surface = Math.min(surface, height(low.getX() + x, low.getZ() + z));
        int y = Math.max(surface - 15 - random.nextInt(10), -54);
        BlockPos target = base.getZeroPositionWithTransform(
            low.atY(y), net.minecraft.world.level.block.Mirror.NONE, rotation);
        int[] empty = {0};
        base.getBoundingBox(settings, target).forAllCorners(p -> {
            BlockState s = get(p);
            if (s.isAir() || s.is(Blocks.LAVA) || s.is(Blocks.WATER)) empty[0]++;
        });
        if (empty[0] > 4) {
            print("fossil:" + overlayRules, seed, false, random);
            return;
        }
        processors("fossil_rot").list().forEach(settings::addProcessor);
        base.placeInWorld(level, target, target, settings, random, 260);
        settings.clearProcessors();
        processors(overlayRules).list().forEach(settings::addProcessor);
        overlay.placeInWorld(level, target, target, settings, random, 260);
        print("fossil:" + overlayRules, seed, true, random);
    }

    static Feature feature(String id) {
        var json = com.google.gson.JsonParser.parseReader(new java.io.InputStreamReader(
            CarvedFeatureReference.class.getResourceAsStream("/data/minecraft/worldgen/feature/" + id + ".json")));
        return Feature.DIRECT_CODEC.parse(RegistryOps.create(JsonOps.INSTANCE, worldgen), json).getOrThrow();
    }

    /** The `sculk_patch` of the two vanilla sequences, with `growth` extra rounds. */
    static void sculk(int growth, String in, long seed) {
        scene = in;
        blocks.clear();
        var json = com.google.gson.JsonParser.parseString(
            "{\"type\":\"minecraft:sculk_patch\",\"amount_per_charge\":32,\"charge_count\":10,\"growth_rounds\":" + growth
            + ",\"spread_attempts\":64,\"spread_rounds\":1}");
        var patch = Feature.DIRECT_CODEC.parse(RegistryOps.create(JsonOps.INSTANCE, registries), json).getOrThrow();
        var random = new WorldgenRandom(new XoroshiroRandomSource(seed));
        BlockPos origin = new BlockPos(8, in.equals("cave") ? 58 : 64, 8);
        boolean placed = patch.place(level(WorldGenLevel.class), null, random, origin);
        print("sculk:" + growth + ":" + in, seed, placed, random);
    }

    /** A configured feature of the data in a scene, placed by a generator that is never asked. */
    static void named(String id, String in, int y, long seed) throws Exception {
        scene = in;
        blocks.clear();
        var random = new WorldgenRandom(new XoroshiroRandomSource(seed));
        boolean placed = feature(id).place(level(WorldGenLevel.class), generator(), random, new BlockPos(8, y, 8));
        print("named:" + id + ":" + in + ":" + y, seed, placed, random);
    }

    static ChunkGenerator generator() throws ReflectiveOperationException {
        var field = sun.misc.Unsafe.class.getDeclaredField("theUnsafe");
        field.setAccessible(true);
        return (ChunkGenerator) ((sun.misc.Unsafe) field.get(null)).allocateInstance(DebugLevelSource.class);
    }

    public static void main(String[] a) throws Exception {
        net.minecraft.SharedConstants.tryDetectVersion();
        net.minecraft.server.Bootstrap.bootStrap();
        var layer = RegistryAccess.fromRegistryOfRegistries(BuiltInRegistries.REGISTRY);
        var manager = new MultiPackResourceManager(
            PackType.SERVER_DATA, List.of(ServerPacksSource.createVanillaPackSource().fullResources()));
        TagLoader.loadTagsForExistingRegistries(manager, layer).forEach(Registry.PendingTags::apply);
        registries = layer;
        var blocksAndTags = TagLoader.buildUpdatedLookups(layer, List.of());
        var loaded = RegistryDataLoader.load(manager, blocksAndTags,
            RegistryDataLoader.WORLD_REGISTRIES, Runnable::run).join();
        worldgen = HolderLookup.Provider.create(
            Stream.concat(blocksAndTags.stream(), loaded.listRegistries()));
        var crevasse = feature("ice_crevasse");
        long[] seeds = {1L, 2L, 3L, 42L, 12345L, -7788990011L, 424242424242L, 987654321L};
        for (long seed : seeds) {
            scene = "ice";
            blocks.clear();
            var random = new WorldgenRandom(new XoroshiroRandomSource(seed));
            boolean placed = crevasse.place(level(WorldGenLevel.class), null, random, new BlockPos(8, 90, 8));
            print("crevasse", seed, placed, random);
        }
        String[] templates = {"desert_well/well", "spring/sulfur_spring_small_1", "spring/sulfur_spring_medium_2",
            "spring/sulfur_spring_large_1", "spring/sulfur_spring_extra_large_1"};
        for (String id : templates)
            for (long seed : new long[] {1L, 2L, 3L, 12345L}) templated(id, seed);
        for (String rules : new String[] {"fossil_coal", "fossil_diamonds"})
            for (long seed : seeds) fossil(rules, seed);
        for (int growth : new int[] {0, 2})
            for (String in : new String[] {"stone", "cave"})
                for (long seed : seeds) sculk(growth, in, seed);
        for (long seed : seeds) {
            named("warm_ocean_vegetation", "reef", 54, seed);
            named("moss_patch", "cave", 60, seed);
            named("moss_patch_ceiling", "cave", 60, seed);
            named("lush_caves_clay", "cave", 60, seed);
            named("cave_vine", "cave", 63, seed);
        }
    }
}
