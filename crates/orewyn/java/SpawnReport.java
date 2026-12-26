import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import net.minecraft.SharedConstants;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Registry;
import net.minecraft.core.RegistryAccess;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.server.Bootstrap;
import net.minecraft.server.packs.PackType;
import net.minecraft.server.packs.repository.ServerPacksSource;
import net.minecraft.server.packs.resources.MultiPackResourceManager;
import net.minecraft.tags.FluidTags;
import net.minecraft.tags.TagLoader;
import net.minecraft.world.entity.EntityType;
import net.minecraft.world.entity.MobCategory;
import net.minecraft.world.entity.ai.attributes.DefaultAttributes;
import net.minecraft.world.level.EmptyBlockGetter;
import net.minecraft.world.level.NaturalSpawner;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.material.FluidState;
import net.minecraft.world.phys.AABB;

/**
 * Writes what the natural spawn cycle needs from the server's classes, for
 * {@code orewyn::vanilla::spawning}: each living entity type but the player with its category and size, and for each block
 * state the types that may stand on it and in it. Run by {@code cargo xtask extract-data}; the
 * output is not committed.
 *
 * <p>{@code on} and {@code inside} are hexadecimal bit sets over {@code types}, in its order.
 * {@code flags}: 1 redstone conductor, 2 water, 4 lava, 8 air.
 */
public final class SpawnReport {
    public static void main(String[] args) throws Exception {
        SharedConstants.tryDetectVersion();
        Bootstrap.bootStrap();
        Bootstrap.validate();
        loadTags();
        List<EntityType<?>> mobs = new ArrayList<>();
        List<String> types = new ArrayList<>();
        for (EntityType<?> type : BuiltInRegistries.ENTITY_TYPE) {
            // Of the MISC types, the living ones, such as villagers and golems: the rules of
            // plugins name them. Vanilla's cycle never spawns them.
            if (BuiltInRegistries.ENTITY_TYPE.getKey(type).getPath().equals("player")
                    || type.getCategory() == MobCategory.MISC && !DefaultAttributes.hasSupplier(type)) {
                continue;
            }
            mobs.add(type);
            AABB box = type.getSpawnAABB(0.0, 0.0, 0.0);
            types.add("{\"name\":\"" + BuiltInRegistries.ENTITY_TYPE.getKey(type) + "\",\"category\":\""
                    + type.getCategory().getName() + "\",\"width\":" + box.getXsize() + ",\"height\":" + box.getYsize()
                    + ",\"far\":" + type.canSpawnFarFromPlayer() + "}");
        }
        Map<String, Integer> ids = new LinkedHashMap<>();
        StringBuilder states = new StringBuilder();
        for (int id = 0; id < Block.BLOCK_STATE_REGISTRY.size(); id++) {
            BlockState s = Block.BLOCK_STATE_REGISTRY.byId(id);
            if (s == null) {
                throw new IllegalStateException("gap in state ids at " + id);
            }
            String kind = kind(s, mobs);
            Integer known = ids.get(kind);
            if (known == null) {
                known = ids.size();
                ids.put(kind, known);
            }
            if (id > 0) {
                states.append(',');
            }
            states.append(known);
        }
        Files.writeString(Path.of(args[0]), "{\n\"types\":[\n" + String.join(",\n", types) + "\n],\n\"kinds\":[\n"
                + String.join(",\n", ids.keySet()) + "\n],\n\"states\":[" + states + "]\n}\n");
    }

    /** One block state as the report has it; states that read the same share one entry. */
    private static String kind(BlockState s, List<EntityType<?>> mobs) {
        var level = EmptyBlockGetter.INSTANCE;
        FluidState fluid = s.getFluidState();
        java.math.BigInteger on = java.math.BigInteger.ZERO;
        java.math.BigInteger inside = java.math.BigInteger.ZERO;
        for (int i = 0; i < mobs.size(); i++) {
            EntityType<?> type = mobs.get(i);
            if (s.isValidSpawn(level, BlockPos.ZERO, type)) {
                on = on.setBit(i);
            }
            if (NaturalSpawner.isValidEmptySpawnBlock(level, BlockPos.ZERO, s, fluid, type)) {
                inside = inside.setBit(i);
            }
        }
        int flags = (s.isRedstoneConductor(level, BlockPos.ZERO) ? 1 : 0)
                | (fluid.is(FluidTags.WATER) ? 2 : 0)
                | (fluid.is(FluidTags.LAVA) ? 4 : 0)
                | (s.isAir() ? 8 : 0);
        return "{\"on\":\"" + on.toString(16) + "\",\"inside\":\"" + inside.toString(16) + "\",\"flags\":" + flags + "}";
    }

    /** The block and fluid tags of the vanilla pack, which the spawn checks read. */
    private static void loadTags() throws IOException {
        var resources = new MultiPackResourceManager(PackType.SERVER_DATA,
                List.of(ServerPacksSource.createVanillaPackSource().fullResources()));
        RegistryAccess.Frozen builtin = RegistryAccess.fromRegistryOfRegistries(BuiltInRegistries.REGISTRY);
        for (Registry.PendingTags<?> tags : TagLoader.loadTagsForExistingRegistries(resources, builtin)) {
            tags.apply();
        }
    }
}
