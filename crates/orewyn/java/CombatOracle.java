import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import com.mojang.authlib.GameProfile;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.UUID;
import java.util.stream.Collectors;
import java.util.stream.Stream;
import net.minecraft.core.Holder;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.core.registries.Registries;
import net.minecraft.network.Connection;
import net.minecraft.network.protocol.PacketFlow;
import net.minecraft.resources.Identifier;
import net.minecraft.resources.ResourceKey;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.level.ClientInformation;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.server.network.CommonListenerCookie;
import net.minecraft.server.network.ServerGamePacketListenerImpl;
import net.minecraft.world.Difficulty;
import net.minecraft.world.InteractionHand;
import net.minecraft.world.effect.MobEffectInstance;
import net.minecraft.world.entity.EntitySpawnReason;
import net.minecraft.world.entity.EntityType;
import net.minecraft.world.entity.EquipmentSlot;
import net.minecraft.world.entity.LivingEntity;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.level.GameType;

/**
 * Plays melee fights in vanilla and writes the health and absorption of the victim after each
 * hit. Run by {@code cargo xtask combat-record}; the replay is the module
 * {@code kernel::combat::recorded} of the tests of the instance.
 *
 * <p>Nothing ticks: the tick is frozen and the players are in no player list. A tick between two
 * hits is what vanilla counts per tick for combat: the attack strength ticker goes up, the damage
 * cooldown and the remaining use time of a shield go down.
 *
 * <p>The attacker stands at the origin and looks south (+z); the victim stands two blocks south
 * and looks back. Bystanders are pigs at {@code [x, z]}.
 *
 * <p>Arguments: the directory of the cases, the directory of the recordings and the version.
 */
public final class CombatOracle {
    private static final double Y = -60;
    /** Ticks since the last attack when a fight begins. */
    private static final int RESTED = 100;

    private final MinecraftServer server;
    private final ServerLevel level;
    private final List<LivingEntity> spawned = new ArrayList<>();

    private CombatOracle(MinecraftServer server) {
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
            CombatOracle oracle = new CombatOracle(server);
            server.submit(() -> {
                server.tickRateManager().setFrozen(true);
                for (int x = -1; x <= 1; x++) {
                    for (int z = -1; z <= 1; z++) {
                        oracle.level.setChunkForced(x, z, true);
                        oracle.level.getChunk(x, z);
                    }
                }
            }).join();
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

    private void record(Path file, Path out, String version) throws Exception {
        JsonObject spec = JsonParser.parseString(Files.readString(file)).getAsJsonObject();
        Gson gson = new GsonBuilder().disableHtmlEscaping().create();
        List<String> lines = new ArrayList<>();
        for (JsonElement fight : spec.getAsJsonArray("fights")) {
            JsonObject result = server.submit(() -> fight(fight.getAsJsonObject())).join();
            lines.add(" " + gson.toJson(result));
        }
        Files.writeString(out, "{\n\"version\": \"" + version + "\",\n"
                + "\"command\": \"cargo xtask combat-record --accept-eula\",\n"
                + "\"fights\": [\n" + lines.stream().collect(Collectors.joining(",\n")) + "\n]\n}\n");
        System.out.println("recorded " + out.getFileName());
    }

    private JsonObject fight(JsonObject spec) {
        try {
            server.setDifficulty(Difficulty.valueOf(text(spec, "difficulty", "normal").toUpperCase()), true);
            LivingEntity attacker = fighter(spec.getAsJsonObject("attacker"), 0, 0);
            LivingEntity victim = fighter(spec.getAsJsonObject("victim"), 2, 180);
            List<LivingEntity> others = bystanders(spec);
            raise(spec.getAsJsonObject("victim"), victim);
            set(attacker, "attackStrengthTicker", RESTED);
            JsonArray hits = new JsonArray();
            for (JsonElement hit : spec.getAsJsonArray("hits")) {
                hits.add(hit(hit.getAsJsonObject(), attacker, victim, others));
            }
            spawned.forEach(LivingEntity::discard);
            spawned.clear();
            JsonObject result = new JsonObject();
            result.add("spec", spec);
            result.add("hits", hits);
            return result;
        } catch (ReflectiveOperationException e) {
            throw new IllegalStateException(e);
        }
    }

    private JsonObject hit(JsonObject spec, LivingEntity attacker, LivingEntity victim,
            List<LivingEntity> others) throws ReflectiveOperationException {
        int ticks = spec.has("ticks") ? spec.get("ticks").getAsInt() : 0;
        for (int i = 0; i < ticks; i++) {
            tick(attacker, victim, others);
        }
        boolean falling = flag(spec, "falling");
        attacker.setOnGround(!falling);
        attacker.fallDistance = falling ? 1.0 : 0.0;
        attacker.setSprinting(flag(spec, "sprinting"));
        // Knockback of the hit before must not move anyone.
        place(attacker, 0, 0, 0);
        place(victim, 0, 2, 180);
        if (attacker instanceof ServerPlayer player) {
            player.attack(victim);
        } else {
            ((Mob) attacker).doHurtTarget(level, victim);
        }
        JsonObject seen = new JsonObject();
        seen.addProperty("health", victim.getHealth());
        seen.addProperty("absorption", victim.getAbsorptionAmount());
        seen.addProperty("blocking", victim.isUsingItem());
        if (!others.isEmpty()) {
            JsonArray health = new JsonArray();
            others.forEach(o -> health.add(o.getHealth()));
            seen.add("others", health);
        }
        return seen;
    }

    private static void tick(LivingEntity attacker, LivingEntity victim, List<LivingEntity> others)
            throws ReflectiveOperationException {
        set(attacker, "attackStrengthTicker", (int) get(attacker, "attackStrengthTicker") + 1);
        cool(victim);
        others.forEach(CombatOracle::cool);
        if (victim.isUsingItem()) {
            set(victim, "useItemRemaining", (int) get(victim, "useItemRemaining") - 1);
        }
    }

    private static void cool(LivingEntity entity) {
        if (entity.damageCooldownTime > 0) {
            entity.damageCooldownTime--;
        }
    }

    private static void place(LivingEntity entity, double x, double z, float yaw) {
        entity.snapTo(x + 0.5, Y, z + 0.5, yaw, 0);
        entity.setYHeadRot(yaw);
        entity.setDeltaMovement(0, 0, 0);
    }

    private List<LivingEntity> bystanders(JsonObject spec) throws ReflectiveOperationException {
        List<LivingEntity> others = new ArrayList<>();
        if (spec.has("bystanders")) {
            for (JsonElement at : spec.getAsJsonArray("bystanders")) {
                LivingEntity pig = mob("pig");
                JsonArray a = at.getAsJsonArray();
                place(pig, a.get(0).getAsDouble(), a.get(1).getAsDouble(), 0);
                level.addFreshEntity(pig);
                spawned.add(pig);
                others.add(pig);
            }
        }
        return others;
    }

    private LivingEntity mob(String type) {
        EntityType<?> kind = BuiltInRegistries.ENTITY_TYPE.getValue(Identifier.parse(type));
        return (LivingEntity) kind.create(level, EntitySpawnReason.COMMAND);
    }

    private ServerPlayer player() throws ReflectiveOperationException {
        GameProfile profile = new GameProfile(UUID.randomUUID(), "oracle");
        ServerPlayer player = new ServerPlayer(server, level, profile, ClientInformation.createDefault());
        // A connection without a channel queues what is sent to it.
        player.connection = new ServerGamePacketListenerImpl(server, new Connection(PacketFlow.SERVERBOUND),
                player, CommonListenerCookie.createInitial(profile, false));
        // Vanilla does not hurt a player whose client has not loaded.
        Method loaded = ServerGamePacketListenerImpl.class.getDeclaredMethod("markClientLoaded");
        loaded.setAccessible(true);
        loaded.invoke(player.connection);
        // The server's default game mode is creative, which nothing hurts.
        player.setGameMode(GameType.SURVIVAL);
        return player;
    }

    private LivingEntity fighter(JsonObject spec, double z, float yaw)
            throws ReflectiveOperationException {
        String type = text(spec, "type", "player");
        LivingEntity entity = type.equals("player") ? player() : mob(type);
        place(entity, 0, z, yaw);
        if (spec.has("weapon")) {
            entity.setItemSlot(EquipmentSlot.MAINHAND, stack(spec.get("weapon").getAsString(), spec));
        }
        if (spec.has("armor")) {
            for (var piece : spec.getAsJsonObject("armor").entrySet()) {
                JsonObject worn = piece.getValue().getAsJsonObject();
                entity.setItemSlot(EquipmentSlot.byName(piece.getKey()),
                        stack(worn.get("item").getAsString(), worn));
            }
        }
        // Puts the attribute modifiers of the items on, as the entity's next tick would.
        Method update = LivingEntity.class.getDeclaredMethod("detectEquipmentUpdates");
        update.setAccessible(true);
        update.invoke(entity);
        if (spec.has("effects")) {
            for (var effect : spec.getAsJsonObject("effects").entrySet()) {
                var holder = BuiltInRegistries.MOB_EFFECT.get(Identifier.parse(effect.getKey())).orElseThrow();
                entity.addEffect(new MobEffectInstance(holder, 600, effect.getValue().getAsInt()));
            }
        }
        return entity;
    }

    private ItemStack stack(String id, JsonObject spec) {
        ItemStack stack = new ItemStack(BuiltInRegistries.ITEM.getValue(Identifier.parse(id)));
        if (spec.has("enchantments")) {
            var registry = level.registryAccess().lookupOrThrow(Registries.ENCHANTMENT);
            for (var e : spec.getAsJsonObject("enchantments").entrySet()) {
                Holder<net.minecraft.world.item.enchantment.Enchantment> holder = registry.getOrThrow(
                        ResourceKey.create(Registries.ENCHANTMENT, Identifier.parse(e.getKey())));
                stack.enchant(holder, e.getValue().getAsInt());
            }
        }
        return stack;
    }

    /** Raises a shield that the victim has held up for {@code shield} ticks. */
    private void raise(JsonObject spec, LivingEntity victim) throws ReflectiveOperationException {
        if (!spec.has("shield")) {
            return;
        }
        ItemStack shield = stack("shield", new JsonObject());
        victim.setItemSlot(EquipmentSlot.OFFHAND, shield);
        victim.startUsingItem(InteractionHand.OFF_HAND);
        set(victim, "useItemRemaining", shield.getUseDuration(victim) - spec.get("shield").getAsInt());
    }

    private static Field field(String name) throws NoSuchFieldException {
        Field field = LivingEntity.class.getDeclaredField(name);
        field.setAccessible(true);
        return field;
    }

    private static Object get(LivingEntity entity, String name) throws ReflectiveOperationException {
        return field(name).get(entity);
    }

    private static void set(LivingEntity entity, String name, int value)
            throws ReflectiveOperationException {
        field(name).set(entity, value);
    }

    private static boolean flag(JsonObject spec, String key) {
        return spec.has(key) && spec.get(key).getAsBoolean();
    }

    private static String text(JsonObject spec, String key, String otherwise) {
        return spec.has(key) ? spec.get(key).getAsString() : otherwise;
    }
}
