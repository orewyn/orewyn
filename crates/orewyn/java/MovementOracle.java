import com.google.gson.Gson;
import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import com.mojang.authlib.GameProfile;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Set;
import java.util.UUID;
import java.util.stream.Stream;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Direction;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.core.registries.Registries;
import net.minecraft.commands.arguments.blocks.BlockStateParser;
import net.minecraft.resources.Identifier;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.tags.FluidTags;
import net.minecraft.world.damagesource.DamageSource;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.effect.MobEffectInstance;
import net.minecraft.world.entity.EntityType;
import net.minecraft.world.entity.LivingEntity;
import net.minecraft.world.entity.PathfinderMob;
import net.minecraft.world.entity.ai.control.JumpControl;
import net.minecraft.world.entity.ai.control.MoveControl;
import net.minecraft.world.entity.EquipmentSlot;
import net.minecraft.world.entity.Pose;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.Items;
import net.minecraft.world.level.ChunkPos;
import net.minecraft.world.level.GameType;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.piston.MovingPistonBlock;
import net.minecraft.world.level.block.piston.PistonMovingBlockEntity;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.phys.Vec3;

/**
 * Walks a player through orewyn's movement cases with the movement code of the vanilla game and
 * writes where it is after each tick. Run by {@code cargo xtask movement-record}.
 *
 * <p>The client class for the own player is not in the server, so {@link Walker} turns the held
 * keys into the inputs of a player the way that class does, and the shared player class of the
 * game does the rest.
 *
 * <p>A case with a {@code mob} walks a mob of that type instead: {@link Puppet} has the movement
 * code of every mob, and its case takes the place of its AI.
 *
 * <p>A part of the keys with a {@code push} gives the walker a velocity before its first tick, as
 * the client takes one from the server: {@code set} replaces its own, {@code add} adds to it.
 *
 * <p>Arguments: the case directory, the output directory and the version.
 */
public final class MovementOracle {
    private MovementOracle() {}

    public static void main(String[] args) throws Exception {
        net.minecraft.server.Main.main(new String[] {"--nogui"});
        MinecraftServer server = BehaviourOracle.server();
        try {
            while (!server.isReady()) {
                Thread.sleep(100);
            }
            server.submit(() -> server.tickRateManager().setFrozen(true)).join();
            try (Stream<Path> cases = Files.list(Path.of(args[0]))) {
                for (Path file : cases.sorted().toList()) {
                    JsonObject spec = JsonParser.parseString(Files.readString(file)).getAsJsonObject();
                    List<String> moves = server.submit(() -> record(server.overworld(), spec)).join();
                    write(Path.of(args[1]).resolve(file.getFileName()), args[2], moves);
                }
            }
        } finally {
            server.halt(false);
        }
    }

    private static List<String> record(ServerLevel level, JsonObject spec) {
        List<BlockPos> placed = new ArrayList<>();
        for (JsonElement e : spec.getAsJsonArray("blocks")) {
            JsonObject block = e.getAsJsonObject();
            BlockState state = parse(level, block.get("state").getAsString());
            BlockPos from = pos(block.getAsJsonArray("at"));
            BlockPos to = block.has("to") ? pos(block.getAsJsonArray("to")) : from;
            for (BlockPos p : BlockPos.betweenClosed(from, to)) {
                BlockPos at = p.immutable();
                level.getChunk(ChunkPos.containing(at).x(), ChunkPos.containing(at).z());
                // Not even the shape of a neighbour changes: a case places what it means.
                level.setBlock(at, state, 2 | 16);
                placed.add(at);
            }
        }
        Steered body = spec.has("mob") ? Puppet.of(level, spec) : new Walker(level, spec);
        Pistons pistons = Pistons.of(level, spec, (Entity) body, placed);
        List<String> moves = new ArrayList<>();
        for (JsonElement e : spec.getAsJsonArray("keys")) {
            JsonObject part = e.getAsJsonObject();
            for (int i = 0; i < part.get("ticks").getAsInt(); i++) {
                body.press(part, i == 0);
                pistons.step(moves.size());
                body.step();
                moves.add(body.line());
            }
        }
        pistons.done();
        placed.forEach(p -> level.setBlock(p, Blocks.AIR.defaultBlockState(), 2 | 16));
        return moves;
    }

    /**
     * The blocks that a case has pistons move: each of {@code pistons} puts a moving block at
     * {@code at} before the tick {@code tick}, on its way in the direction {@code facing}. The level
     * is frozen, so their block entities are ticked here, as the client ticks them.
     */
    private record Pistons(ServerLevel level, JsonObject spec, Entity walker, List<BlockPos> placed,
            List<PistonMovingBlockEntity> moving) {
        static Pistons of(ServerLevel level, JsonObject spec, Entity walker, List<BlockPos> placed) {
            // A moving block only pushes the entities that are in the level.
            if (spec.has("pistons") && !level.addFreshEntity(walker)) {
                throw new IllegalStateException("the walker did not join the level");
            }
            return new Pistons(level, spec, walker, placed, new ArrayList<>());
        }

        void step(int tick) {
            if (!spec.has("pistons")) {
                return;
            }
            for (PistonMovingBlockEntity block : moving) {
                if (!block.isRemoved()) {
                    PistonMovingBlockEntity.tick(level, block.getBlockPos(), block.getBlockState(), block);
                }
            }
            for (JsonElement e : spec.getAsJsonArray("pistons")) {
                JsonObject piston = e.getAsJsonObject();
                if (piston.get("tick").getAsInt() == tick) {
                    start(piston);
                }
            }
        }

        private void start(JsonObject piston) {
            BlockPos at = pos(piston.getAsJsonArray("at"));
            Direction facing = Direction.byName(piston.get("facing").getAsString());
            BlockState state = Blocks.MOVING_PISTON.defaultBlockState().setValue(MovingPistonBlock.FACING, facing);
            level.setBlock(at, state, 2 | 16);
            PistonMovingBlockEntity block = new PistonMovingBlockEntity(
                    at, state, parse(level, piston.get("moved").getAsString()), facing, true, false);
            level.setBlockEntity(block);
            moving.add(block);
            placed.add(at);
        }

        void done() {
            if (spec.has("pistons")) {
                walker.discard();
            }
        }
    }

    private static BlockPos pos(JsonArray a) {
        return new BlockPos(a.get(0).getAsInt(), a.get(1).getAsInt(), a.get(2).getAsInt());
    }

    private static BlockState parse(ServerLevel level, String text) {
        try {
            return BlockStateParser.parseForBlock(level.registryAccess().lookupOrThrow(Registries.BLOCK), text, false)
                    .blockState();
        } catch (Exception e) {
            throw new IllegalArgumentException(text, e);
        }
    }

    /** One line for each tick, so that a change reads well in a diff. */
    private static void write(Path out, String version, List<String> moves) throws Exception {
        Files.writeString(
                out,
                "{\n\"version\": \"" + version + "\",\n"
                        + "\"command\": \"cargo xtask movement-record --accept-eula\",\n"
                        + "\"moves\": [\n " + String.join(",\n ", moves) + "\n]\n}\n");
        System.out.println("recorded " + out.getFileName());
    }

    /** What the keys of a case steer. */
    private interface Steered {
        void press(JsonObject part, boolean first);

        void step();

        String line();
    }

    /**
     * One tick as a level runs it. Without the common part the old position stays at the start,
     * and a player that stands still touches every block on the straight way from there.
     */
    private static void levelTick(Entity entity) {
        entity.commonTick();
        entity.tick();
    }

    private static final Gson GSON = new Gson();

    private static void start(Entity entity, JsonObject spec) {
        JsonArray start = spec.getAsJsonArray("start");
        entity.snapTo(start.get(0).getAsDouble(), start.get(1).getAsDouble(), start.get(2).getAsDouble());
    }

    private static void turn(Entity entity, JsonObject part, boolean first) {
        if (first && part.has("look")) {
            JsonArray look = part.getAsJsonArray("look");
            entity.setYRot(look.get(0).getAsFloat());
            entity.setXRot(look.get(1).getAsFloat());
        }
        if (part.has("turn")) {
            JsonArray turn = part.getAsJsonArray("turn");
            entity.setYRot(entity.getYRot() + turn.get(0).getAsFloat());
            entity.setXRot(Math.clamp(entity.getXRot() + turn.get(1).getAsFloat(), -90.0F, 90.0F));
        }
    }

    /** A part with {@code effects} replaces the active ones: each name has its amplifier. */
    private static void effects(LivingEntity entity, JsonObject part, boolean first) {
        if (!first || !part.has("effects")) {
            return;
        }
        entity.removeAllEffects();
        for (var effect : part.getAsJsonObject("effects").entrySet()) {
            var type = BuiltInRegistries.MOB_EFFECT.get(Identifier.parse(effect.getKey())).orElseThrow();
            entity.addEffect(new MobEffectInstance(type, -1, effect.getValue().getAsInt()));
        }
    }

    /** A part with {@code push} gives a velocity, in blocks per tick, before its first tick. */
    private static void push(Entity entity, JsonObject part, boolean first) {
        if (!first || !part.has("push")) {
            return;
        }
        JsonObject push = part.getAsJsonObject("push");
        if (push.has("set")) {
            entity.setDeltaMovement(vector(push.getAsJsonArray("set")));
        } else {
            entity.addDeltaMovement(vector(push.getAsJsonArray("add")));
        }
    }

    private static Vec3 vector(JsonArray a) {
        return new Vec3(a.get(0).getAsDouble(), a.get(1).getAsDouble(), a.get(2).getAsDouble());
    }

    private static float axis(Set<String> held, String plus, String minus) {
        return (held.contains(plus) ? 1.0F : 0.0F) - (held.contains(minus) ? 1.0F : 0.0F);
    }

    /**
     * A mob with the body of the case's type and no goals. The keys set what a mob's controls set:
     * the inputs, at the case's {@code speed}, and jumping.
     */
    private static final class Puppet extends PathfinderMob implements Steered {
        private Set<String> held = Set.of();
        private final float pace;

        @SuppressWarnings("unchecked")
        static Puppet of(ServerLevel level, JsonObject spec) {
            Identifier id = Identifier.parse(spec.get("mob").getAsString());
            EntityType<?> type = BuiltInRegistries.ENTITY_TYPE.getValue(id);
            return new Puppet((EntityType<? extends PathfinderMob>) type, level, spec);
        }

        private Puppet(EntityType<? extends PathfinderMob> type, ServerLevel level, JsonObject spec) {
            super(type, level);
            pace = spec.get("speed").getAsFloat();
            start(this, spec);
            getNavigation().setCanFloat(spec.has("floats"));
            moveControl = new MoveControl<>(this) {
                @Override
                public void tick() {
                    setSpeed(pace);
                    setZza(pace * axis(held, "forward", "back"));
                    setXxa(pace * axis(held, "left", "right"));
                }
            };
            jumpControl = new JumpControl(this) {
                @Override
                public void tick() {
                    setJumping(held.contains("jump"));
                }
            };
        }

        @Override
        public void press(JsonObject part, boolean first) {
            held = Set.of(part.get("hold").getAsString().split(" "));
            MovementOracle.turn(this, part, first);
            MovementOracle.effects(this, part, first);
            MovementOracle.push(this, part, first);
        }

        @Override
        public void step() {
            levelTick(this);
        }

        /** A long fall would leave a dead mob, which does not move. */
        @Override
        public boolean hurtServer(ServerLevel level, DamageSource source, float amount) {
            return false;
        }

        @Override
        public String line() {
            return GSON.toJson(new Object[] {
                getX(), getY(), getZ(), getYRot(), 0.0F, onGround(), horizontalCollision, false, false, false
            });
        }
    }

    /** A player whose keys come from a case. */
    private static final class Walker extends Player implements Steered {
        private Set<String> held = Set.of();
        private Set<String> before = Set.of();
        private boolean sneaks;

        Walker(ServerLevel level, JsonObject spec) {
            super(level, new GameProfile(new UUID(0, 1), "walker"));
            start(this, spec);
            getAbilities().invulnerable = true;
            if (spec.has("elytra")) {
                setItemSlot(EquipmentSlot.CHEST, new ItemStack(Items.ELYTRA));
            }
            setItemSlot(EquipmentSlot.MAINHAND, new ItemStack(Items.SHIELD));
            if (spec.has("fly")) {
                getAbilities().mayfly = true;
                getAbilities().flying = true;
            }
        }

        @Override
        public void press(JsonObject part, boolean first) {
            before = held;
            held = Set.of(part.get("hold").getAsString().split(" "));
            MovementOracle.turn(this, part, first);
            MovementOracle.effects(this, part, first);
            MovementOracle.push(this, part, first);
            if (held.contains("use") && !isUsingItem()) {
                startUsingItem(net.minecraft.world.InteractionHand.MAIN_HAND);
            } else if (!held.contains("use") && isUsingItem()) {
                stopUsingItem();
            }
        }

        @Override
        public void step() {
            levelTick(this);
        }

        @Override
        public String line() {
            return GSON.toJson(new Object[] {
                getX(), getY(), getZ(), getYRot(), getXRot(), onGround(), horizontalCollision, isSprinting(),
                isShiftKeyDown(), isFallFlying()
            });
        }

        @Override
        public void aiStep() {
            sneaks = !getAbilities().flying
                    && !isSwimming()
                    && canPlayerFitWithinBlocksAndEntitiesWhen(Pose.CROUCHING)
                    && (before.contains("sneak") || !canPlayerFitWithinBlocksAndEntitiesWhen(Pose.STANDING));
            boolean ahead = axis(held, "forward", "back") > 0.0F;
            boolean slow = (isCrouching() || isVisuallyCrawling()) && !isEyeInFluid(FluidTags.WATER);
            if (ahead && held.contains("sprint") && !isUsingItem() && !slow && !isFallFlying()) {
                setSprinting(true);
            }
            boolean swims = isSwimming() && isInWater();
            if (!ahead || isUsingItem() || (!swims && horizontalCollision && !minorHorizontalCollision)) {
                setSprinting(false);
            }
            if (held.contains("jump") && !before.contains("jump") && !onClimbable()) {
                tryToStartFallFlying();
            }
            if (isInWater() && isShiftKeyDown() && !getAbilities().flying) {
                goDownInWater();
            }
            if (getAbilities().flying) {
                int way = (held.contains("jump") ? 1 : 0) - (held.contains("sneak") ? 1 : 0);
                if (way != 0) {
                    addDeltaMovement(new Vec3(0.0, way * getAbilities().getFlyingSpeed() * 3.0F, 0.0));
                }
            }
            super.aiStep();
            if (onGround() && getAbilities().flying) {
                getAbilities().flying = false;
            }
        }

        @Override
        protected void applyInput() {
            float side = axis(held, "left", "right");
            float ahead = axis(held, "forward", "back");
            jumping = held.contains("jump");
            xxa = 0.0F;
            zza = 0.0F;
            if (side == 0.0F && ahead == 0.0F) {
                return;
            }
            float length = 0.98F;
            if (isUsingItem()) {
                length *= 0.2F;
            }
            if (isCrouching() || isVisuallyCrawling()) {
                length *= 0.3F;
            }
            // Two keys reach the corner of the square of inputs, up to the length of 1.
            float keys = (float) Math.sqrt(side * side + ahead * ahead);
            length = Math.min(length * keys, 1.0F);
            xxa = side / keys * length;
            zza = ahead / keys * length;
        }

        /** A wall that the player only grazes does not end its sprint: 8 degrees. */
        @Override
        protected boolean isHorizontalCollisionMinor(Vec3 moved) {
            Vec3 wish = new Vec3(xxa, 0.0, zza).yRot((float) -Math.toRadians(getYRot()));
            Vec3 flat = new Vec3(moved.x, 0.0, moved.z);
            double lengths = wish.length() * flat.length();
            return lengths > 1.0E-5 && wish.dot(flat) / lengths > Math.cos(Math.toRadians(8.0));
        }

        @Override
        public boolean isShiftKeyDown() {
            return held.contains("sneak");
        }

        @Override
        public boolean isCrouching() {
            return sneaks;
        }

        @Override
        public boolean isClientAuthoritative() {
            return false;
        }

        @Override
        public GameType gameMode() {
            return GameType.SURVIVAL;
        }
    }
}
