import java.util.*;
import net.minecraft.core.registries.Registries;
import net.minecraft.tags.EnchantmentTags;
import net.minecraft.util.RandomSource;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.Items;
import net.minecraft.world.item.enchantment.EnchantmentHelper;
import net.minecraft.world.item.enchantment.EnchantmentInstance;

/**
 * Prints what an enchanting table offers for fixed seeds, with the server's own
 * {@code EnchantmentHelper}: the loop is {@code EnchantmentMenu}'s.
 *
 * <p>One line per case: item, bookshelves, seed, then for each button
 * {@code cost clue result}. See README.md.
 */
public class EnchantReference {
    public static void main(String[] args) throws Exception {
        net.minecraft.SharedConstants.tryDetectVersion();
        net.minecraft.server.Bootstrap.bootStrap();
        LootReference.load();
        var registry = LootReference.access.lookupOrThrow(Registries.ENCHANTMENT);
        var table = registry.get(EnchantmentTags.IN_ENCHANTING_TABLE).orElseThrow();
        var items = new ItemStack[] {new ItemStack(Items.BOOK), new ItemStack(Items.DIAMOND_SWORD),
                new ItemStack(Items.IRON_PICKAXE), new ItemStack(Items.DIAMOND_CHESTPLATE),
                new ItemStack(Items.GOLDEN_BOOTS), new ItemStack(Items.BOW), new ItemStack(Items.FISHING_ROD),
                new ItemStack(Items.TRIDENT), new ItemStack(Items.MACE), new ItemStack(Items.STICK)};
        for (var item : items) {
            String name = net.minecraft.core.registries.BuiltInRegistries.ITEM.getKey(item.getItem()).toString();
            for (int shelves : new int[] {0, 4, 8, 15, 20}) {
                for (int seed : new int[] {0, 1, 42, -987654321, Integer.MAX_VALUE}) {
                    var line = new StringBuilder(name).append('\t').append(shelves).append('\t').append(seed);
                    var random = RandomSource.create();
                    random.setSeed(seed);
                    int[] costs = new int[3];
                    for (int i = 0; i < 3; i++) {
                        costs[i] = EnchantmentHelper.getEnchantmentCost(random, i, shelves, item);
                        if (costs[i] < i + 1) costs[i] = 0;
                    }
                    for (int i = 0; i < 3; i++) {
                        String clue = "-";
                        var result = new ArrayList<String>();
                        if (costs[i] > 0) {
                            random.setSeed(seed + i);
                            List<EnchantmentInstance> list =
                                    EnchantmentHelper.selectEnchantment(random, item, costs[i], table.stream());
                            if (item.is(Items.BOOK) && list.size() > 1) list.remove(random.nextInt(list.size()));
                            if (!list.isEmpty()) {
                                var shown = list.get(random.nextInt(list.size()));
                                clue = registry.getId(shown.enchantment().value()) + ":" + shown.level();
                            }
                            for (var chosen : list) {
                                result.add(chosen.enchantment().getRegisteredName() + "=" + chosen.level());
                            }
                        }
                        line.append('\t').append(costs[i]).append(' ').append(clue).append(' ')
                                .append(result.isEmpty() ? "-" : String.join(",", result));
                    }
                    System.out.println(line);
                }
            }
        }
    }
}
