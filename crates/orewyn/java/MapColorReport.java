import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import net.minecraft.SharedConstants;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Direction;
import net.minecraft.server.Bootstrap;
import net.minecraft.world.level.EmptyBlockGetter;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.material.FluidState;

/**
 * Writes what a map shows of every block state, for orewyn's filled maps: one integer for each
 * state ID, in ID order. Run by {@code cargo xtask extract-data}; the output is not committed.
 *
 * <p>Bits 0 to 7: the map colour of the state. Bits 8 to 15: the colour that a map takes for the
 * state where it is the top of a column of fluid, which is the fluid's own when the up face is
 * not sturdy. Bit 16: the state holds a fluid.
 */
public final class MapColorReport {
    public static void main(String[] args) throws IOException {
        SharedConstants.tryDetectVersion();
        Bootstrap.bootStrap();
        Bootstrap.validate();
        int count = Block.BLOCK_STATE_REGISTRY.size();
        StringBuilder out = new StringBuilder("[");
        for (int id = 0; id < count; id++) {
            BlockState state = Block.BLOCK_STATE_REGISTRY.byId(id);
            FluidState fluid = state.getFluidState();
            boolean own = fluid.isEmpty()
                    || state.isFaceSturdy(EmptyBlockGetter.INSTANCE, BlockPos.ZERO, Direction.UP);
            BlockState surface = own ? state : fluid.createLegacyBlock();
            long entry = color(state) | color(surface) << 8 | (fluid.isEmpty() ? 0 : 1 << 16);
            out.append(id > 0 ? "," : "").append(entry);
        }
        out.append("]\n");
        Files.writeString(Path.of(args[0]), out);
    }

    private static int color(BlockState state) {
        return state.getMapColor(EmptyBlockGetter.INSTANCE, BlockPos.ZERO).id;
    }
}
