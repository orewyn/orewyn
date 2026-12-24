import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonNull;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.HashMap;
import java.util.Map;
import net.minecraft.SharedConstants;
import net.minecraft.commands.arguments.blocks.BlockStateParser;
import net.minecraft.core.BlockPos;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.server.Bootstrap;
import net.minecraft.world.level.BlockGetter;
import net.minecraft.world.level.ClipContext;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.entity.BlockEntity;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.material.FluidState;
import net.minecraft.world.phys.BlockHitResult;
import net.minecraft.world.phys.HitResult;
import net.minecraft.world.phys.Vec3;
import net.minecraft.world.phys.shapes.CollisionContext;

/**
 * Asks vanilla's {@code BlockGetter.clip} what the rays of {@code crates/orewyn/tests/rays/cases.json}
 * hit among the blocks of each case, and writes the answers. Run by {@code cargo xtask ray-record}.
 * It needs no server.
 *
 * <p>Arguments: the cases, the recording to write and the version.
 */
public final class RayOracle {
    public static void main(String[] args) throws Exception {
        SharedConstants.tryDetectVersion();
        Bootstrap.bootStrap();
        JsonArray answers = new JsonArray();
        for (JsonElement e : JsonParser.parseString(Files.readString(Path.of(args[0]))).getAsJsonArray()) {
            answers.add(answer(e.getAsJsonObject()));
        }
        JsonObject out = new JsonObject();
        out.addProperty("version", args[2]);
        out.add("cases", answers);
        Gson gson = new GsonBuilder().serializeNulls().create();
        Files.writeString(Path.of(args[1]), gson.toJson(out) + "\n");
    }

    private static JsonObject answer(JsonObject test) throws Exception {
        Map<BlockPos, BlockState> blocks = new HashMap<>();
        JsonArray placed = new JsonArray();
        for (Map.Entry<String, JsonElement> at : test.getAsJsonObject("blocks").entrySet()) {
            String[] xyz = at.getKey().split(",");
            BlockPos pos = new BlockPos(Integer.parseInt(xyz[0]), Integer.parseInt(xyz[1]), Integer.parseInt(xyz[2]));
            BlockState state = BlockStateParser
                .parseForBlock(BuiltInRegistries.BLOCK, at.getValue().getAsString(), false)
                .blockState();
            blocks.put(pos, state);
            JsonArray entry = ints(pos.getX(), pos.getY(), pos.getZ());
            entry.add(Block.getId(state));
            placed.add(entry);
        }
        World world = new World(blocks);
        JsonArray rays = new JsonArray();
        for (JsonElement e : test.getAsJsonArray("rays")) {
            JsonObject ray = e.getAsJsonObject();
            ClipContext.Block shape = ray.get("shape").getAsString().equals("collision")
                ? ClipContext.Block.COLLIDER
                : ClipContext.Block.OUTLINE;
            ClipContext.Fluid fluid = switch (ray.get("fluids").getAsString()) {
                case "sources" -> ClipContext.Fluid.SOURCE_ONLY;
                case "any" -> ClipContext.Fluid.ANY;
                default -> ClipContext.Fluid.NONE;
            };
            BlockHitResult hit = world.clip(new ClipContext(
                point(ray.getAsJsonArray("from")), point(ray.getAsJsonArray("to")), shape, fluid,
                CollisionContext.empty()));
            JsonObject answer = ray.deepCopy();
            if (hit.getType() == HitResult.Type.MISS) {
                answer.add("hit", JsonNull.INSTANCE);
            } else {
                JsonObject found = new JsonObject();
                BlockPos pos = hit.getBlockPos();
                found.add("pos", ints(pos.getX(), pos.getY(), pos.getZ()));
                found.addProperty("face", hit.getDirection().getName());
                JsonArray at = new JsonArray();
                at.add(hit.getLocation().x);
                at.add(hit.getLocation().y);
                at.add(hit.getLocation().z);
                found.add("point", at);
                found.addProperty("state", Block.getId(world.getBlockState(pos)));
                answer.add("hit", found);
            }
            rays.add(answer);
        }
        JsonObject out = new JsonObject();
        out.addProperty("name", test.get("name").getAsString());
        out.add("blocks", placed);
        out.add("rays", rays);
        return out;
    }

    private static JsonArray ints(int x, int y, int z) {
        JsonArray out = new JsonArray();
        out.add(x);
        out.add(y);
        out.add(z);
        return out;
    }

    private static Vec3 point(JsonArray at) {
        return new Vec3(at.get(0).getAsDouble(), at.get(1).getAsDouble(), at.get(2).getAsDouble());
    }

    /** The blocks of one case in an endless air. */
    private record World(Map<BlockPos, BlockState> blocks) implements BlockGetter {
        @Override
        public BlockEntity getBlockEntity(BlockPos pos) {
            return null;
        }

        @Override
        public BlockState getBlockState(BlockPos pos) {
            return blocks.getOrDefault(pos, Blocks.AIR.defaultBlockState());
        }

        @Override
        public FluidState getFluidState(BlockPos pos) {
            return getBlockState(pos).getFluidState();
        }

        @Override
        public int getHeight() {
            return 384;
        }

        @Override
        public int getMinY() {
            return -64;
        }
    }
}
