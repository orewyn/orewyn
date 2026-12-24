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
import net.minecraft.world.level.material.Fluids;

/**
 * Writes the behaviour flags of every block state that world generation reads, for orewyn's
 * feature placement: one integer for each state ID, in ID order, and the class chain of each block. Run by `cargo xtask extract-data`; the
 * output is not committed.
 *
 * <p>Bits: 0 air, 1 replaceable, 2 solid, 3 liquid, 4 unused, 5 can occlude, 6 solid render, 7 full
 * collision block, 8 no collision shape, 9 fluid is source (the fluid state of the block is a source), 10 fluid
 * non-empty, 11 fluid falling; bits 12 to 17: the face is sturdy for down, up, north, south, west, east; bits
 * 18 to 21: fluid level (1 to 8, as {@code FluidState.getAmount}); bit 22 is lava (otherwise water); bits 23 to 28: the face supports the centre; bits 29 to 34: the face supports the rim
 * ({@code SupportType.RIGID}); bit 35: redstone conductor; bits 36 to 40: the instrument that a note block
 * takes from the block, as the ordinal of {@code NoteBlockInstrument}.
 */
public final class BlockReport {
    private static final Direction[] DIRS = {
        Direction.DOWN, Direction.UP, Direction.NORTH, Direction.SOUTH, Direction.WEST, Direction.EAST
    };

    public static void main(String[] args) throws IOException {
        SharedConstants.tryDetectVersion();
        Bootstrap.bootStrap();
        Bootstrap.validate();
        int count = Block.BLOCK_STATE_REGISTRY.size();
        StringBuilder out = new StringBuilder("[");
        for (int id = 0; id < count; id++) {
            BlockState s = Block.BLOCK_STATE_REGISTRY.byId(id);
            long f = 0;
            f |= s.isAir() ? 1 : 0;
            f |= s.canBeReplaced() ? 1 << 1 : 0;
            f |= s.isSolid() ? 1 << 2 : 0;
            f |= s.liquid() ? 1 << 3 : 0;
            f |= s.canOcclude() ? 1 << 5 : 0;
            f |= s.isSolidRender() ? 1 << 6 : 0;
            f |= s.isCollisionShapeFullBlock(EmptyBlockGetter.INSTANCE, BlockPos.ZERO) ? 1 << 7 : 0;
            f |= s.getCollisionShape(EmptyBlockGetter.INSTANCE, BlockPos.ZERO).isEmpty() ? 1 << 8 : 0;
            FluidState fluid = s.getFluidState();
            if (!fluid.isEmpty()) {
                f |= 1 << 10;
                f |= fluid.isSource() ? 1 << 9 : 0;
                f |= fluid.isFalling() ? 1 << 11 : 0;
                f |= ((long) fluid.getAmount()) << 18;
                // Not `FluidTags.LAVA`: no tag is loaded here, so a tag test is always false.
                f |= fluid.getType() == Fluids.LAVA ? 1L << 22 : 0;
            }
            for (int i = 0; i < 6; i++) {
                if (s.isFaceSturdy(EmptyBlockGetter.INSTANCE, BlockPos.ZERO, DIRS[i])) {
                    f |= 1L << (12 + i);
                }
                if (s.isFaceSturdy(EmptyBlockGetter.INSTANCE, BlockPos.ZERO, DIRS[i],
                        net.minecraft.world.level.block.SupportType.CENTER)) {
                    f |= 1L << (23 + i);
                }
                if (s.isFaceSturdy(EmptyBlockGetter.INSTANCE, BlockPos.ZERO, DIRS[i],
                        net.minecraft.world.level.block.SupportType.RIGID)) {
                    f |= 1L << (29 + i);
                }
            }
            f |= s.isRedstoneConductor(EmptyBlockGetter.INSTANCE, BlockPos.ZERO) ? 1L << 35 : 0;
            f |= (long) s.instrument().ordinal() << 36;
            out.append(id > 0 ? "," : "").append(f);
        }
        out.append("]\n");
        Files.writeString(Path.of(args[0]), out);
        // The class chain of each block, for the survival rules of plants (`canSurvive`).
        StringBuilder classes = new StringBuilder("{");
        boolean first = true;
        for (Block block : net.minecraft.core.registries.BuiltInRegistries.BLOCK) {
            StringBuilder chain = new StringBuilder();
            for (Class<?> c = block.getClass(); c != null && c != Object.class; c = c.getSuperclass()) {
                chain.append(chain.length() > 0 ? "," : "").append('"').append(c.getSimpleName()).append('"');
            }
            classes.append(first ? "" : ",").append('"')
                .append(net.minecraft.core.registries.BuiltInRegistries.BLOCK.getKey(block))
                .append("\":[").append(chain).append(']');
            first = false;
        }
        Files.writeString(Path.of(args[1]), classes.append("}\n"));
    }
}
