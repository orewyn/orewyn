import com.google.gson.JsonArray;
import com.mojang.serialization.JsonOps;
import java.lang.reflect.*;
import java.util.*;
import java.util.concurrent.atomic.AtomicReference;
import net.minecraft.core.Holder;
import net.minecraft.core.RegistryAccess;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.core.registries.Registries;
import net.minecraft.resources.Identifier;
import net.minecraft.resources.ResourceKey;
import net.minecraft.server.*;
import net.minecraft.server.packs.repository.ServerPacksSource;
import net.minecraft.util.RandomSource;
import net.minecraft.util.context.ContextKey;
import net.minecraft.util.context.ContextMap;
import net.minecraft.world.RandomSequences;
import net.minecraft.world.SimpleContainer;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.Items;
import net.minecraft.world.item.enchantment.Enchantments;
import net.minecraft.world.level.WorldDataConfiguration;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.storage.loot.*;
import net.minecraft.world.level.storage.loot.parameters.LootContextParams;

/**
 * Loads the vanilla data pack with the server's own loaders and prints the drops
 * of every loot table for fixed seeds, without starting a server.
 *
 * <p>A {@code ServerLevel} is faked with only its registries, so no entity, world
 * or origin exists: conditions on those are false. See README.md.
 */
public class LootReference {
    static ReloadableServerResources resources;
    static RegistryAccess access;
    static Object level;

    public static void main(String[] args) throws Exception {
        net.minecraft.SharedConstants.tryDetectVersion();
        net.minecraft.server.Bootstrap.bootStrap();
        load();
        if (args.length > 0 && args[0].equals("bench")) {
            bench();
            return;
        }
        var out = new StringBuilder();
        var keys = new TreeMap<String, LootTable>();
        var tables = resources.fullRegistries().lookup().lookupOrThrow(Registries.LOOT_TABLE);
        tables.listElements().forEach(h -> keys.put(h.key().identifier().toString(), h.value()));
        out.append("# tables ").append(keys.size()).append('\n');
        for (var entry : keys.entrySet()) {
            String name = entry.getKey();
            if (name.startsWith("minecraft:blocks/")) {
                blockCases(out, name, entry.getValue());
            } else {
                for (long seed : new long[] {1L, 42L, -987654321987L}) {
                    cases(out, name, entry.getValue(), seed, seed == 42L ? 2.5F : 0.0F, null, null, "");
                }
            }
        }
        sequenceCases(out, keys);
        fillCases(out, keys);
        System.out.print(out);
    }

    /** The tables of benches/roll.rs, timed after a warm-up. */
    static void bench() throws Exception {
        var tables = resources.fullRegistries().lookup().lookupOrThrow(Registries.LOOT_TABLE);
        var leaves = net.minecraft.world.level.block.Blocks.OAK_LEAVES.defaultBlockState();
        for (String name : new String[] {"blocks/oak_leaves", "entities/zombie", "chests/simple_dungeon",
                "chests/end_city_treasure"}) {
            var key = ResourceKey.create(Registries.LOOT_TABLE, Identifier.withDefaultNamespace(name));
            var table = tables.getOrThrow(key).value();
            var context = context(0.0F, null, leaves, "shears", RandomSource.create(1L));
            long items = 0;
            double best = Double.MAX_VALUE;
            for (int round = 0; round < 20; round++) {
                long start = System.nanoTime();
                for (int i = 0; i < 50_000; i++) items += roll(table, context).size();
                best = Math.min(best, (System.nanoTime() - start) / 50_000.0);
            }
            System.out.println(name + " " + best + " ns (" + items + " stacks)");
        }
    }

    static void blockCases(StringBuilder out, String name, LootTable table) throws Exception {
        var id = Identifier.parse(name.replace("blocks/", ""));
        Block block = BuiltInRegistries.BLOCK.containsKey(id) ? BuiltInRegistries.BLOCK.getValue(id) : null;
        List<BlockState> states = block == null ? List.of() : block.getStateDefinition().getPossibleStates();
        // Each table: the last state (grown crops) bare and in a blast with
        // fortune, then a state picked by the seed with silk touch or shears.
        BlockState last = states.isEmpty() ? null : states.get(states.size() - 1);
        cases(out, name, table, 1000L, 0.0F, null, last, "none");
        cases(out, name, table, 7L, 0.0F, 3.0F, last, "fortune");
        long seed = 1001L + Math.floorMod(name.hashCode(), 2);
        BlockState picked = states.isEmpty() ? null : states.get((int) (name.hashCode() & 0x7fffffff) % states.size());
        cases(out, name, table, seed, 0.0F, null, picked, seed == 1001L ? "silk" : "shears");
    }

    static ItemStack tool(String name) {
        var enchantments = access.lookupOrThrow(Registries.ENCHANTMENT);
        ItemStack stack = switch (name) {
            case "shears" -> new ItemStack(Items.SHEARS);
            case "fortune", "silk" -> new ItemStack(Items.DIAMOND_PICKAXE);
            default -> null;
        };
        if (name.equals("fortune")) stack.enchant(enchantments.getOrThrow(Enchantments.FORTUNE), 3);
        if (name.equals("silk")) stack.enchant(enchantments.getOrThrow(Enchantments.SILK_TOUCH), 1);
        return stack;
    }

    static LootContext context(float luck, Float explosion, BlockState state, String toolName, RandomSource random)
            throws Exception {
        var builder = ContextMap.builder();
        if (explosion != null) builder.set(LootContextParams.EXPLOSION_RADIUS, explosion);
        if (state != null) builder.set(LootContextParams.BLOCK_STATE, state);
        ItemStack tool = tool(toolName);
        if (tool != null) builder.set(LootContextParams.TOOL, tool);
        var params = builder.build();
        var lootParams = new LootParams((net.minecraft.server.level.ServerLevel) level, params, Map.of(), luck);
        var constructor = LootContext.class.getDeclaredConstructor(
                LootParams.class, RandomSource.class, net.minecraft.core.HolderGetter.Provider.class);
        constructor.setAccessible(true);
        return constructor.newInstance(lootParams, random, resources.fullRegistries().lookup());
    }

    static List<ItemStack> roll(LootTable table, LootContext context) {
        var drops = new ArrayList<ItemStack>();
        // getRandomItems without its feature filter: split stacks over their maximum.
        table.getRandomItemsRaw(context, stack -> {
            if (stack.getCount() < stack.getMaxStackSize()) {
                if (!stack.isEmpty()) drops.add(stack);
                return;
            }
            for (int left = stack.getCount(); left > 0; ) {
                var part = stack.copyWithCount(Math.min(stack.getMaxStackSize(), left));
                left -= part.getCount();
                drops.add(part);
            }
        });
        return drops;
    }

    static String encode(ItemStack stack) {
        var ops = access.createSerializationContext(JsonOps.INSTANCE);
        return ItemStack.CODEC.encodeStart(ops, stack).getOrThrow().toString();
    }

    static String encode(List<ItemStack> drops) {
        var parts = new ArrayList<String>();
        for (var stack : drops) parts.add(encode(stack));
        return "[" + String.join(",", parts) + "]";
    }

    static String properties(BlockState state) {
        if (state == null) return "-";
        var parts = new ArrayList<String>();
        state.getValues().forEach(v -> parts.add(v.property().getName() + "=" + v.valueName()));
        Collections.sort(parts);
        return BuiltInRegistries.BLOCK.getKey(state.getBlock()) + "[" + String.join(",", parts) + "]";
    }

    static void cases(StringBuilder out, String name, LootTable table, long seed, float luck, Float explosion,
            BlockState state, String tool) throws Exception {
        var context = context(luck, explosion, state, tool, RandomSource.create(seed));
        out.append("roll\t").append(name).append('\t').append(seed).append('\t').append(luck).append('\t')
                .append(explosion == null ? "-" : explosion.toString()).append('\t')
                .append(tool.isEmpty() ? "none" : tool).append('\t').append(properties(state)).append('\t')
                .append(encode(roll(table, context))).append('\n');
    }

    static void sequenceCases(StringBuilder out, Map<String, LootTable> keys) throws Exception {
        for (long world : new long[] {0L, 42L, -7L}) {
            var sequences = new RandomSequences();
            for (String name : new String[] {"minecraft:chests/end_city_treasure", "minecraft:chests/village/village_weaponsmith",
                    "minecraft:entities/zombie", "minecraft:gameplay/piglin_bartering"}) {
                for (int i = 0; i < 4; i++) {
                    var random = sequences.get(Identifier.parse(name), world);
                    var context = context(0.0F, null, null, "", random);
                    out.append("seq\t").append(world).append('\t').append(name).append('\t')
                            .append(encode(roll(keys.get(name), context))).append('\n');
                }
            }
        }
    }

    @SuppressWarnings("unchecked")
    static void fillCases(StringBuilder out, Map<String, LootTable> keys) throws Exception {
        var slots = LootTable.class.getDeclaredMethod("getAvailableSlots", net.minecraft.world.Container.class, RandomSource.class);
        var split = LootTable.class.getDeclaredMethod("shuffleAndSplitItems",
                it.unimi.dsi.fastutil.objects.ObjectArrayList.class, int.class, RandomSource.class);
        slots.setAccessible(true);
        split.setAccessible(true);
        for (var entry : keys.entrySet()) {
            if (!entry.getKey().startsWith("minecraft:chests/")) continue;
            for (long seed : new long[] {5L, 99L}) {
                RandomSource random = RandomSource.create(seed);
                var context = context(0.0F, null, null, "", random);
                var items = new it.unimi.dsi.fastutil.objects.ObjectArrayList<ItemStack>(roll(entry.getValue(), context));
                var container = new SimpleContainer(27);
                container.setItem(3, new ItemStack(Items.STONE));
                var free = (List<Integer>) slots.invoke(entry.getValue(), container, random);
                split.invoke(entry.getValue(), items, free.size(), random);
                var placed = new ArrayList<String>();
                for (var stack : items) {
                    if (free.isEmpty()) break;
                    int slot = free.remove(free.size() - 1);
                    placed.add(slot + ":" + encode(stack));
                }
                out.append("fill\t").append(entry.getKey()).append('\t').append(seed).append('\t')
                        .append('[').append(String.join(",", placed.stream().map(p -> {
                            int at = p.indexOf(':');
                            return "[" + p.substring(0, at) + "," + p.substring(at + 1) + "]";
                        }).toList())).append("]\n");
            }
        }
    }

    static void set(Object target, Class<?> type, String field, Object value) throws Exception {
        var f = type.getDeclaredField(field);
        var unsafeField = sun.misc.Unsafe.class.getDeclaredField("theUnsafe");
        unsafeField.setAccessible(true);
        var unsafe = (sun.misc.Unsafe) unsafeField.get(null);
        unsafe.putObject(target, unsafe.objectFieldOffset(f), value);
    }

    static void load() throws Exception {
        var repository = ServerPacksSource.createVanillaTrustedRepository();
        var config = new WorldLoader.InitConfig(
                new WorldLoader.PackConfig(repository, WorldDataConfiguration.DEFAULT, false, false),
                net.minecraft.commands.Commands.CommandSelection.DEDICATED,
                net.minecraft.server.permissions.PermissionSet.NO_PERMISSIONS);
        var result = new AtomicReference<RegistryAccess>();
        var executor = java.util.concurrent.ForkJoinPool.commonPool();
        var tasks = new java.util.concurrent.LinkedBlockingQueue<Runnable>();
        java.util.concurrent.Executor main = tasks::add;
        var future = WorldLoader.load(config,
                context -> new WorldLoader.DataLoadOutput<>(null, context.datapackDimensions()),
                (manager, res, layers, cookie) -> {
                    res.updateComponentsAndStaticRegistryTags();
                    resources = res;
                    result.set(layers.compositeAccess());
                    return res;
                }, executor, main);
        while (!future.isDone()) {
            var task = tasks.poll(50, java.util.concurrent.TimeUnit.MILLISECONDS);
            if (task != null) task.run();
        }
        future.get();
        access = result.get();
        var unsafeField = sun.misc.Unsafe.class.getDeclaredField("theUnsafe");
        unsafeField.setAccessible(true);
        var unsafe = (sun.misc.Unsafe) unsafeField.get(null);
        level = unsafe.allocateInstance(net.minecraft.server.level.ServerLevel.class);
        set(level, net.minecraft.world.level.Level.class, "registryAccess", access);
    }
}
