import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import java.util.TreeMap;

import com.mojang.serialization.Codec;

import net.minecraft.SharedConstants;
import net.minecraft.advancements.predicates.MinMaxBounds;
import net.minecraft.commands.arguments.IntegerArgument;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.nbt.CompoundTag;
import net.minecraft.nbt.NbtOps;
import net.minecraft.nbt.Tag;
import net.minecraft.server.Bootstrap;
import net.minecraft.server.players.SleepStatus;
import net.minecraft.world.level.border.WorldBorder;
import net.minecraft.world.level.gamerules.GameRule;
import net.minecraft.world.level.gamerules.GameRuleMap;
import net.minecraft.world.level.saveddata.WeatherData;

/**
 * Records what the vanilla classes say about the world rules of orewyn (ADR 0133):
 * the game rules, the sleeping count, the world border over ticks and the NBT
 * of the three saved files. Writes one text file for each into the folder given.
 *
 * <p>Run it from the repository root with the server jar and libraries that
 * {@code cargo xtask extract-data} leaves in {@code .cache}:
 *
 * <pre>
 * java -cp ".cache/versions/26.4.1/server-26.4.1.jar:$(find .cache/libraries -name '*.jar' | paste -sd:)" \
 *     xtask/java/WorldRulesOracle.java crates/orewyn-vanilla/tests/rules/data
 * </pre>
 */
public class WorldRulesOracle {
    public static void main(String[] args) throws Exception {
        SharedConstants.tryDetectVersion();
        Bootstrap.bootStrap();
        Path out = Path.of(args[0]);
        Files.createDirectories(out);
        gameRules(out);
        sleep(out);
        border(out);
        saved(out);
    }

    private static void write(Path out, String name, String what, List<String> lines) throws IOException {
        List<String> all = new ArrayList<>();
        all.add("# " + what);
        all.add("# Java Edition 26.4.1. Recorded by xtask/java/WorldRulesOracle.java.");
        all.addAll(lines);
        Files.write(out.resolve(name), all);
    }

    private static void gameRules(Path out) throws Exception {
        List<String> lines = new ArrayList<>();
        BuiltInRegistries.GAME_RULE.stream()
            .sorted(Comparator.comparing((GameRule<?> r) -> r.getIdentifier().toString()))
            .forEach(r -> {
                String range = range(r);
                lines.add(r.getIdentifier() + "\t" + r.category().id().getPath() + "\t"
                    + r.gameRuleType().getSerializedName() + "\t" + r.defaultValue() + "\t" + range + "\t"
                    + !r.requiredFeatures().isSubsetOf(net.minecraft.world.flag.FeatureFlags.VANILLA_SET));
            });
        write(out, "gamerules.tsv", "id, category, type, default, min, max, needs an experiment", lines);
    }

    /** The bounds of an integer rule's command argument; "-" where there is none. */
    private static String range(GameRule<?> rule) {
        try {
            var field = GameRule.class.getDeclaredField("argument");
            field.setAccessible(true);
            if (!(field.get(rule) instanceof IntegerArgument argument)) {
                return "-\t-";
            }
            var bounds = IntegerArgument.class.getDeclaredField("bounds");
            bounds.setAccessible(true);
            var b = (MinMaxBounds.Bounds<?>) bounds.get(argument);
            return b.min().map(Object::toString).orElse("-") + "\t" + b.max().map(Object::toString).orElse("-");
        } catch (ReflectiveOperationException e) {
            throw new IllegalStateException(e);
        }
    }

    private static void sleep(Path out) throws Exception {
        List<String> lines = new ArrayList<>();
        var active = SleepStatus.class.getDeclaredField("activePlayers");
        active.setAccessible(true);
        for (int players : new int[] {0, 1, 2, 3, 7, 10, 33, 101, 1000, 65537}) {
            SleepStatus status = new SleepStatus();
            active.setInt(status, players);
            for (int percent : new int[] {0, 1, 33, 50, 67, 99, 100, 101, 200}) {
                lines.add(players + "\t" + percent + "\t" + status.sleepersNeeded(percent));
            }
        }
        write(out, "sleep.tsv", "active players, percentage, sleepers needed", lines);
    }

    private static String state(WorldBorder b) {
        return b.getSize() + "\t" + b.getMinX() + "\t" + b.getMaxX() + "\t" + b.getMinZ() + "\t" + b.getMaxZ()
            + "\t" + b.getLerpTime() + "\t" + b.getLerpTarget() + "\t" + b.getStatus().name()
            + "\t" + b.getDistanceToBorder(3.5, -2.25) + "\t" + b.isWithinBounds(7.5, 0.0);
    }

    private static void border(Path out) throws Exception {
        List<String> lines = new ArrayList<>();
        WorldBorder b = new WorldBorder();
        lines.add("default\t" + state(b));
        b.setCenter(10.5, -4.0);
        b.setSize(64.0);
        lines.add("static\t" + state(b));
        b.lerpSizeBetween(64.0, 8.0, 7L, 0L);
        lines.add("shrink\t" + state(b));
        for (int i = 0; i < 8; i++) {
            b.tick();
            lines.add("tick\t" + state(b));
        }
        b.lerpSizeBetween(8.0, 20.0, 3L, 0L);
        for (int i = 0; i < 4; i++) {
            b.tick();
            lines.add("tick\t" + state(b));
        }
        b.setCenter(2.9999984E7, 0.0);
        b.setSize(1000.0);
        lines.add("edge\t" + state(b));
        write(out, "border.tsv",
            "step, size, minX, maxX, minZ, maxZ, lerp time, lerp target, status, distance from (3.5,-2.25), (7.5,0) inside",
            lines);
    }

    private static <T> void flat(List<String> lines, String file, Codec<T> codec, T value) {
        Tag tag = codec.encodeStart(NbtOps.INSTANCE, value).getOrThrow();
        TreeMap<String, Tag> sorted = new TreeMap<>();
        CompoundTag compound = (CompoundTag) tag;
        compound.keySet().forEach(k -> sorted.put(k, compound.get(k)));
        sorted.forEach((k, v) -> lines.add(file + "\t" + k + "\t" + v.getType().getName() + "\t" + v));
    }

    private static void saved(Path out) throws Exception {
        List<String> lines = new ArrayList<>();
        lines.add("path\tweather\t" + WeatherData.TYPE.id());
        lines.add("path\tgame_rules\t" + GameRuleMap.TYPE.id());
        lines.add("path\tworld_border\t" + WorldBorder.TYPE.id());
        flat(lines, "weather", WeatherData.CODEC, new WeatherData(5, 1200, 3400, true, false));
        GameRuleMap rules = GameRuleMap.of(BuiltInRegistries.GAME_RULE.stream()
            .filter(r -> r.requiredFeatures().isSubsetOf(net.minecraft.world.flag.FeatureFlags.VANILLA_SET)));
        flat(lines, "game_rules", GameRuleMap.CODEC, rules);
        WorldBorder b = new WorldBorder();
        b.setCenter(10.5, -4.0);
        b.setDamagePerBlock(0.5);
        b.setSafeZone(2.0);
        b.setWarningBlocks(9);
        b.setWarningTime(40);
        b.lerpSizeBetween(64.0, 8.0, 100L, 0L);
        b.tick();
        flat(lines, "world_border", WorldBorder.CODEC, b);
        write(out, "saved.tsv", "file, key, NBT type, value", lines);
    }
}
