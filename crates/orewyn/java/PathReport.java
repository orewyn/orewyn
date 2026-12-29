import java.io.IOException;
import java.lang.reflect.Method;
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
import net.minecraft.core.registries.Registries;
import net.minecraft.server.Bootstrap;
import net.minecraft.server.packs.PackType;
import net.minecraft.server.packs.repository.ServerPacksSource;
import net.minecraft.server.packs.resources.MultiPackResourceManager;
import net.minecraft.tags.FluidTags;
import net.minecraft.tags.TagLoader;
import net.minecraft.world.level.BlockGetter;
import net.minecraft.world.level.EmptyBlockGetter;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.entity.BlockEntity;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.material.FluidState;
import net.minecraft.world.level.pathfinder.PathComputationType;
import net.minecraft.world.level.pathfinder.WalkNodeEvaluator;
import net.minecraft.world.phys.shapes.VoxelShape;

/**
 * Writes what pathfinding sees in every block state, for {@code orewyn::kernel::path}. Run by
 * {@code cargo xtask extract-data}; the output is not committed.
 *
 * <p>Each kind is {@code [path type, collision top, air, land pathfindable, water, no fluid,
 * solid]}, as {@code PathBlock} has them. The path type is that of a block in no block tag:
 * {@code PathStates} applies the tags of the world's packs (ADR-2585).
 */
public final class PathReport {
    public static void main(String[] args) throws Exception {
        SharedConstants.tryDetectVersion();
        Bootstrap.bootStrap();
        Bootstrap.validate();
        loadTags();
        Method fromState = WalkNodeEvaluator.class.getDeclaredMethod(
                "getPathTypeFromState", BlockGetter.class, BlockPos.class);
        fromState.setAccessible(true);
        Map<String, Integer> ids = new LinkedHashMap<>();
        List<String> kinds = new ArrayList<>();
        StringBuilder states = new StringBuilder();
        for (int id = 0; id < Block.BLOCK_STATE_REGISTRY.size(); id++) {
            BlockState s = Block.BLOCK_STATE_REGISTRY.byId(id);
            if (s == null) {
                throw new IllegalStateException("gap in state ids at " + id);
            }
            VoxelShape shape = s.getCollisionShape(EmptyBlockGetter.INSTANCE, BlockPos.ZERO);
            double top = shape.isEmpty() ? 0.0 : shape.bounds().maxY;
            FluidState fluid = s.getFluidState();
            String kind = "[\"" + fromState.invoke(null, only(s), BlockPos.ZERO) + "\"," + top + "," + s.isAir()
                    + "," + s.isPathfindable(PathComputationType.LAND) + "," + fluid.is(FluidTags.WATER) + ","
                    + fluid.isEmpty() + "," + s.isSolid() + "]";
            Integer known = ids.get(kind);
            if (known == null) {
                known = kinds.size();
                ids.put(kind, known);
                kinds.add(kind);
            }
            if (id > 0) {
                states.append(',');
            }
            states.append(known);
        }
        Files.writeString(Path.of(args[0]),
                "{\n\"kinds\":[\n" + String.join(",\n", kinds) + "\n],\n\"states\":[" + states + "]\n}\n");
    }

    /** The fluid tags of the vanilla pack, and every block tag empty. */
    private static void loadTags() {
        var resources = new MultiPackResourceManager(PackType.SERVER_DATA,
                List.of(ServerPacksSource.createVanillaPackSource().fullResources()));
        RegistryAccess.Frozen builtin = RegistryAccess.fromRegistryOfRegistries(BuiltInRegistries.REGISTRY);
        TagLoader.loadTagsForExistingRegistries(resources, builtin).forEach(Registry.PendingTags::apply);
        BuiltInRegistries.BLOCK.prepareTagReload(new TagLoader.LoadResult<>(Registries.BLOCK, Map.of())).apply();
    }

    /** A world with {@code state} at every position. */
    private static BlockGetter only(BlockState state) {
        return new BlockGetter() {
            @Override
            public BlockState getBlockState(BlockPos pos) {
                return pos.equals(BlockPos.ZERO) ? state : Blocks.AIR.defaultBlockState();
            }

            @Override
            public FluidState getFluidState(BlockPos pos) {
                return getBlockState(pos).getFluidState();
            }

            @Override
            public BlockEntity getBlockEntity(BlockPos pos) {
                return null;
            }

            @Override
            public int getHeight() {
                return 384;
            }

            @Override
            public int getMinY() {
                return -64;
            }
        };
    }
}
