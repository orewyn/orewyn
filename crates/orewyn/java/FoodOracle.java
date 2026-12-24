import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import com.mojang.authlib.GameProfile;
import java.lang.reflect.Method;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.UUID;
import java.util.stream.Collectors;
import java.util.stream.Stream;
import net.minecraft.core.BlockPos;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.network.Connection;
import net.minecraft.network.protocol.PacketFlow;
import net.minecraft.resources.Identifier;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.level.ClientInformation;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.server.network.CommonListenerCookie;
import net.minecraft.server.network.ServerGamePacketListenerImpl;
import net.minecraft.world.Difficulty;
import net.minecraft.world.InteractionHand;
import net.minecraft.world.effect.MobEffectInstance;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.Pose;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.level.GameType;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.gamerules.GameRules;

/**
 * Plays hunger, eating and healing on a vanilla {@code ServerPlayer} on each difficulty and
 * writes health, food, saturation and exhaustion on each tick where one of them changes. Run by
 * {@code cargo xtask food-record}; the replay is the module {@code kernel::combat::nourishment}
 * of the tests of the instance.
 *
 * <p>The server's tick is frozen and the player is in no player list. One tick is what vanilla
 * does for a player: the actions of its packets (start to use an item, a move through the
 * movement statistics, a jump), then {@code tick} and {@code doTick}, which run the effects, the
 * item in use, the peaceful regeneration and the food data.
 *
 * <p>Arguments: the directory of the cases, the directory of the recordings and the version.
 */
public final class FoodOracle {
    private static final double Y = -60;
    /** Blocks of water above the floor at x = 8 (feet only) and x = 12 (over the head). */
    private static final int WADE = 8;
    private static final int DEEP = 12;

    private final MinecraftServer server;
    private final ServerLevel level;

    private FoodOracle(MinecraftServer server) {
        this.server = server;
        this.level = server.overworld();
    }

    public static void main(String[] args) throws Exception {
        net.minecraft.server.Main.main(new String[] {"--nogui"});
        MinecraftServer server = BehaviourOracle.server();
        try {
            while (!server.isReady()) {
                Thread.sleep(100);
            }
            FoodOracle oracle = new FoodOracle(server);
            server.submit(oracle::prepare).join();
            // The forced chunks take a moment to hold entities.
            Thread.sleep(3000);
            try (Stream<Path> cases = Files.list(Path.of(args[0]))) {
                for (Path file : cases.sorted().toList()) {
                    oracle.record(file, Path.of(args[1]).resolve(file.getFileName()), args[2]);
                }
            }
        } finally {
            server.halt(false);
        }
    }

    private void prepare() {
        server.tickRateManager().setFrozen(true);
        level.setChunkForced(0, 0, true);
        level.getChunk(0, 0);
        for (int x = -1; x <= 1; x++) {
            for (int z = -1; z <= 1; z++) {
                level.setBlock(new BlockPos(WADE + x, (int) Y, 8 + z), Blocks.WATER.defaultBlockState(), 2);
                for (int y = 0; y < 3; y++) {
                    level.setBlock(new BlockPos(DEEP + x, (int) Y + y, 8 + z),
                            Blocks.WATER.defaultBlockState(), 2);
                }
            }
        }
    }

    private void record(Path file, Path out, String version) throws Exception {
        JsonObject spec = JsonParser.parseString(Files.readString(file)).getAsJsonObject();
        Gson gson = new GsonBuilder().disableHtmlEscaping().create();
        List<String> lines = new ArrayList<>();
        for (JsonElement element : spec.getAsJsonArray("cases")) {
            JsonObject one = element.getAsJsonObject();
            JsonObject runs = new JsonObject();
            for (Difficulty difficulty : Difficulty.values()) {
                runs.add(difficulty.name().toLowerCase(), server.submit(() -> play(one, difficulty)).join());
            }
            JsonObject result = new JsonObject();
            result.add("spec", one);
            result.add("runs", runs);
            lines.add(" " + gson.toJson(result));
        }
        Files.writeString(out, "{\n\"version\": \"" + version + "\",\n"
                + "\"command\": \"cargo xtask food-record --accept-eula\",\n"
                + "\"cases\": [\n" + lines.stream().collect(Collectors.joining(",\n")) + "\n]\n}\n");
        System.out.println("recorded " + out.getFileName());
    }

    /** The rows {@code [tick, health, food, saturation, exhaustion, eating]} of one run. */
    private JsonArray play(JsonObject spec, Difficulty difficulty) {
        try {
            server.setDifficulty(difficulty, true);
            level.getGameRules().set(GameRules.NATURAL_HEALTH_REGENERATION,
                    !spec.has("natural_regeneration") || spec.get("natural_regeneration").getAsBoolean(), server);
            ServerPlayer player = player(spec);
            JsonArray rows = new JsonArray();
            String last = "";
            int ticks = spec.get("ticks").getAsInt();
            for (int tick = 1; tick <= ticks && player.getHealth() > 0; tick++) {
                for (JsonElement action : spec.getAsJsonArray("actions")) {
                    act(player, action.getAsJsonObject(), tick);
                }
                player.tickCount = tick;
                player.tick();
                player.doTick();
                var food = player.getFoodData();
                JsonArray row = new JsonArray();
                row.add(player.getHealth());
                row.add(food.getFoodLevel());
                row.add(food.getSaturationLevel());
                row.add((float) exhaustion(player));
                row.add(player.isUsingItem());
                if (!row.toString().equals(last)) {
                    last = row.toString();
                    JsonArray seen = new JsonArray();
                    seen.add(tick);
                    seen.addAll(row);
                    rows.add(seen);
                }
            }
            return rows;
        } catch (ReflectiveOperationException e) {
            throw new IllegalStateException(e);
        }
    }

    private static float exhaustion(ServerPlayer player) throws ReflectiveOperationException {
        var field = player.getFoodData().getClass().getDeclaredField("exhaustionLevel");
        field.setAccessible(true);
        return field.getFloat(player.getFoodData());
    }

    private ServerPlayer player(JsonObject spec) throws ReflectiveOperationException {
        GameProfile profile = new GameProfile(UUID.randomUUID(), "oracle");
        ServerPlayer player = new ServerPlayer(server, level, profile, ClientInformation.createDefault());
        // A connection without a channel queues what is sent to it.
        player.connection = new ServerGamePacketListenerImpl(server, new Connection(PacketFlow.SERVERBOUND),
                player, CommonListenerCookie.createInitial(profile, false));
        // Vanilla does not hurt a player whose client has not loaded.
        Method loaded = ServerGamePacketListenerImpl.class.getDeclaredMethod("markClientLoaded");
        loaded.setAccessible(true);
        loaded.invoke(player.connection);
        // The server's default game mode is creative, which never gets hungry.
        player.setGameMode(GameType.SURVIVAL);
        move(player, 0);
        player.setHealth(spec.get("health").getAsFloat());
        player.getFoodData().setFoodLevel(spec.get("food").getAsInt());
        player.getFoodData().setSaturation(spec.get("saturation").getAsFloat());
        if (spec.has("exhaustion")) {
            player.getFoodData().addExhaustion(spec.get("exhaustion").getAsFloat());
        }
        return player;
    }

    private static void move(ServerPlayer player, int x) throws ReflectiveOperationException {
        player.snapTo(x + 0.5, Y, x == 0 ? 0.5 : 8.5, 0, 0);
        player.setDeltaMovement(0, 0, 0);
        Method fluids = Entity.class.getDeclaredMethod("updateFluidInteraction");
        fluids.setAccessible(true);
        fluids.invoke(player);
    }

    /**
     * An action happens at tick {@code at}, or from {@code at} to {@code until}, on every
     * {@code every}th tick.
     */
    private void act(ServerPlayer player, JsonObject action, int tick) throws ReflectiveOperationException {
        int at = action.get("at").getAsInt();
        int until = action.has("until") ? action.get("until").getAsInt() : at;
        int every = action.has("every") ? action.get("every").getAsInt() : 1;
        if (tick < at || tick > until || (tick - at) % every != 0) {
            return;
        }
        String kind = action.get("do").getAsString();
        if (kind.equals("eat")) {
            if (!player.isUsingItem()) {
                ItemStack stack = new ItemStack(BuiltInRegistries.ITEM.getValue(
                        Identifier.parse(action.get("item").getAsString())));
                player.setItemInHand(InteractionHand.MAIN_HAND, stack);
                stack.use(level, player, InteractionHand.MAIN_HAND);
            }
        } else if (kind.equals("effect")) {
            var holder = BuiltInRegistries.MOB_EFFECT.get(
                    Identifier.parse(action.get("effect").getAsString())).orElseThrow();
            player.addEffect(new MobEffectInstance(holder, action.get("ticks").getAsInt(),
                    action.get("amplifier").getAsInt()));
        } else if (kind.equals("jump")) {
            move(player, 0);
            player.setOnGround(true);
            player.setSprinting(action.has("sprinting") && action.get("sprinting").getAsBoolean());
            player.jumpFromGround();
            player.setSprinting(false);
        } else {
            travel(player, kind, action.getAsJsonArray("by"));
        }
    }

    private void travel(ServerPlayer player, String kind, JsonArray by) throws ReflectiveOperationException {
        boolean swimming = kind.equals("swim");
        move(player, kind.equals("wade") ? WADE : swimming || kind.equals("underwater") ? DEEP : 0);
        player.setSwimming(swimming);
        player.setSprinting(swimming || kind.equals("sprint") || kind.equals("airborne"));
        player.setPose(kind.equals("crouch") ? Pose.CROUCHING : Pose.STANDING);
        player.setOnGround(!kind.equals("airborne"));
        player.checkMovementStatistics(by.get(0).getAsDouble(), by.get(1).getAsDouble(), by.get(2).getAsDouble());
        player.setSwimming(false);
        player.setSprinting(false);
        player.setPose(Pose.STANDING);
        move(player, 0);
    }
}
