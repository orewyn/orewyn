import java.io.InputStream;
import java.lang.reflect.InvocationHandler;
import java.lang.reflect.Proxy;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import com.mojang.serialization.JsonOps;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Direction;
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
import net.minecraft.world.level.ServerLevelAccessor;
import net.minecraft.world.level.WorldGenLevel;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.Rotation;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.levelgen.Heightmap;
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
 * Prints hashes of what the `crevasse`, `fossil` and `template` features leave in synthetic
 * worlds. The template glue of `TemplateFeature.place` and `FossilFeature.place` is repeated here
 * because those reach the templates through a running server; the placement is vanilla's.
 */
public class CarvedFeatureReference {
    static final Map<BlockPos, BlockState> blocks = new HashMap<>();
    static String scene;
    static RegistryAccess registries;

    /** The untouched world of a scene; `tests` in Rust build the same one. */
    static BlockState base(int x, int y, int z) {
        int mix = Math.floorMod(x * 31 + y * 17 + z * 11, 97);
        int other = Math.floorMod(x * 13 + y * 29 + z * 23, 89);
        int top = scene.equals("ice") ? 90 + ((x >> 2) + (z >> 3) & 3) : 63;
        if (y > top) return Blocks.AIR.defaultBlockState();
        if (mix == 0) return Blocks.WATER.defaultBlockState();
        if (other == 0) return Blocks.AIR.defaultBlockState();
        return switch (scene) {
            case "ice" -> Blocks.PACKED_ICE.defaultBlockState();
            case "sand" -> Blocks.SAND.defaultBlockState();
            default -> Blocks.STONE.defaultBlockState();
        };
    }

    static BlockState get(BlockPos pos) {
        BlockState set = blocks.get(pos);
        return set != null ? set : base(pos.getX(), pos.getY(), pos.getZ());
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
            case "getHeight" -> args == null ? 384 : height((int) args[1], (int) args[2]);
            case "getBlockEntity" -> java.util.Optional.class.isAssignableFrom(method.getReturnType())
                ? java.util.Optional.empty() : null;
            case "getRandom" -> RandomSource.create(0);
            case "scheduleTick", "updateNeighborsAt" -> null;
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

    public static void main(String[] a) throws Exception {
        net.minecraft.SharedConstants.tryDetectVersion();
        net.minecraft.server.Bootstrap.bootStrap();
        var layer = RegistryAccess.fromRegistryOfRegistries(BuiltInRegistries.REGISTRY);
        var manager = new MultiPackResourceManager(
            PackType.SERVER_DATA, List.of(ServerPacksSource.createVanillaPackSource().fullResources()));
        TagLoader.loadTagsForExistingRegistries(manager, layer).forEach(Registry.PendingTags::apply);
        registries = layer;
        var json = com.google.gson.JsonParser.parseReader(new java.io.InputStreamReader(
            CarvedFeatureReference.class.getResourceAsStream("/data/minecraft/worldgen/feature/ice_crevasse.json")));
        var crevasse = Feature.DIRECT_CODEC
            .parse(RegistryOps.create(JsonOps.INSTANCE, registries), json).getOrThrow();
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
    }
}
