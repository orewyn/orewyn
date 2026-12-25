import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import com.google.gson.JsonElement;
import com.google.gson.JsonNull;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import com.mojang.authlib.GameProfile;
import com.mojang.serialization.JsonOps;
import java.lang.reflect.Field;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.UUID;
import java.util.stream.Collectors;
import java.util.stream.Stream;
import net.minecraft.network.Connection;
import net.minecraft.network.protocol.PacketFlow;
import net.minecraft.resources.RegistryOps;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.level.ClientInformation;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.server.network.CommonListenerCookie;
import net.minecraft.server.network.ServerGamePacketListenerImpl;
import net.minecraft.world.inventory.AnvilMenu;
import net.minecraft.world.inventory.ContainerLevelAccess;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.level.GameType;

/**
 * Puts the two inputs of each case on a vanilla anvil, types its name and writes the result, the
 * cost and what a repair uses up. Run by {@code cargo xtask anvil-record}; the replay is the
 * module {@code instance::item_data::anvil_recorded} of the tests of the instance.
 *
 * <p>Arguments: the directory of the cases, the directory of the recordings and the version.
 */
public final class AnvilOracle {
    private final MinecraftServer server;
    private final RegistryOps<JsonElement> ops;

    private AnvilOracle(MinecraftServer server) {
        this.server = server;
        this.ops = server.registryAccess().createSerializationContext(JsonOps.INSTANCE);
    }

    public static void main(String[] args) throws Exception {
        net.minecraft.server.Main.main(new String[] {"--nogui"});
        MinecraftServer server = BehaviourOracle.server();
        try {
            while (!server.isReady()) {
                Thread.sleep(100);
            }
            AnvilOracle oracle = new AnvilOracle(server);
            try (Stream<Path> cases = Files.list(Path.of(args[0]))) {
                for (Path file : cases.sorted().toList()) {
                    oracle.record(file, Path.of(args[1]).resolve(file.getFileName()), args[2]);
                }
            }
        } finally {
            server.halt(false);
        }
    }

    private void record(Path file, Path out, String version) throws Exception {
        JsonObject spec = JsonParser.parseString(Files.readString(file)).getAsJsonObject();
        Gson gson = new GsonBuilder().disableHtmlEscaping().serializeNulls().create();
        List<String> lines = new ArrayList<>();
        for (JsonElement one : spec.getAsJsonArray("cases")) {
            JsonObject result = server.submit(() -> forge(one.getAsJsonObject())).join();
            lines.add(" " + gson.toJson(result));
        }
        Files.writeString(out, "{\n\"version\": \"" + version + "\",\n"
                + "\"command\": \"cargo xtask anvil-record --accept-eula\",\n"
                + "\"cases\": [\n" + lines.stream().collect(Collectors.joining(",\n")) + "\n]\n}\n");
        System.out.println("recorded " + out.getFileName());
    }

    private ServerPlayer player(boolean creative) {
        GameProfile profile = new GameProfile(UUID.randomUUID(), "oracle");
        ServerPlayer player = new ServerPlayer(server, server.overworld(), profile,
                ClientInformation.createDefault());
        // A connection without a channel queues what is sent to it.
        player.connection = new ServerGamePacketListenerImpl(server, new Connection(PacketFlow.SERVERBOUND),
                player, CommonListenerCookie.createInitial(profile, false));
        player.setGameMode(creative ? GameType.CREATIVE : GameType.SURVIVAL);
        return player;
    }

    private JsonObject forge(JsonObject spec) {
        try {
            AnvilMenu menu = new AnvilMenu(1, player(spec.get("creative").getAsBoolean()).getInventory(),
                    ContainerLevelAccess.NULL);
            menu.getSlot(0).set(stack(spec.get("input")));
            menu.getSlot(1).set(stack(spec.get("addition")));
            menu.setItemName(spec.get("typed").getAsString());
            menu.createResult();
            ItemStack made = menu.getSlot(2).getItem();
            JsonObject result = new JsonObject();
            result.add("spec", spec);
            result.addProperty("cost", menu.getCost());
            result.add("result", made.isEmpty()
                    ? JsonNull.INSTANCE
                    : ItemStack.CODEC.encodeStart(ops, made).getOrThrow());
            int materials = (int) get(menu, "repairItemCountCost");
            result.addProperty("materials", made.isEmpty() ? 0 : materials);
            result.addProperty("only_rename", !made.isEmpty() && (boolean) get(menu, "onlyRenaming"));
            return result;
        } catch (ReflectiveOperationException e) {
            throw new IllegalStateException(e);
        }
    }

    private ItemStack stack(JsonElement spec) {
        return spec.isJsonNull() ? ItemStack.EMPTY : ItemStack.CODEC.parse(ops, spec).getOrThrow();
    }

    private static Object get(AnvilMenu menu, String name) throws ReflectiveOperationException {
        Field field = AnvilMenu.class.getDeclaredField(name);
        field.setAccessible(true);
        return field.get(menu);
    }
}
