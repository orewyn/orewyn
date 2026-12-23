import java.io.BufferedOutputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import net.minecraft.SharedConstants;
import net.minecraft.core.BlockPos;
import net.minecraft.core.HolderLookup;
import net.minecraft.core.component.DataComponentInitializers;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.data.registries.VanillaRegistries;
import net.minecraft.nbt.CompoundTag;
import net.minecraft.nbt.NbtIo;
import net.minecraft.server.Bootstrap;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.EntityBlock;
import net.minecraft.world.level.block.entity.BlockEntity;

/**
 * Writes the data that a new block entity of each block has in a saved chunk: one network NBT
 * compound that maps the block name to the data, with the {@code id} and without the position.
 * Run by {@code cargo xtask extract-data}; the output is not committed.
 */
public final class BlockEntityReport {
    public static void main(String[] args) throws IOException {
        SharedConstants.tryDetectVersion();
        Bootstrap.bootStrap();
        Bootstrap.validate();
        HolderLookup.Provider registries = VanillaRegistries.createWorldLookup();
        // Block entities hold item stacks, which need the default components of their items.
        BuiltInRegistries.DATA_COMPONENT_INITIALIZERS
                .build(registries)
                .forEach(DataComponentInitializers.PendingComponents::apply);
        CompoundTag out = new CompoundTag();
        for (Block block : BuiltInRegistries.BLOCK) {
            if (!(block instanceof EntityBlock entityBlock)) {
                continue;
            }
            BlockEntity entity = entityBlock.newBlockEntity(BlockPos.ZERO, block.defaultBlockState());
            if (entity == null) {
                continue;
            }
            CompoundTag data = entity.saveWithFullMetadata(registries);
            data.remove("x");
            data.remove("y");
            data.remove("z");
            // `ChunkAccess.getBlockEntityNbtForSaving` adds it.
            data.putBoolean("keepPacked", false);
            out.put(BuiltInRegistries.BLOCK.getKey(block).toString(), data);
        }
        try (DataOutputStream file =
                new DataOutputStream(new BufferedOutputStream(Files.newOutputStream(Path.of(args[0]))))) {
            NbtIo.writeAnyTag(out, file);
        }
    }
}
