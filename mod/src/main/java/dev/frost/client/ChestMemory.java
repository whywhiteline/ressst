package dev.frost.client;

import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.core.BlockPos;
import net.minecraft.core.NonNullList;
import net.minecraft.nbt.CompoundTag;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.world.ContainerHelper;
import net.minecraft.world.inventory.AbstractContainerMenu;
import net.minecraft.world.inventory.ChestMenu;
import net.minecraft.world.inventory.ShulkerBoxMenu;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.level.block.ChestBlock;
import net.minecraft.world.level.block.entity.BlockEntity;
import net.minecraft.world.level.block.entity.EnderChestBlockEntity;
import net.minecraft.world.level.block.entity.RandomizableContainerBlockEntity;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.block.state.properties.ChestType;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ConcurrentHashMap;

/**
 * Вміст скринь. В одиночній грі читається зі світу. На сервері клієнт не знає,
 * що лежить у закритій скрині, тому показуємо те, що бачили, коли її відкривали.
 */
public final class ChestMemory {
    private static final Map<String, List<ItemStack>> SEEN = new ConcurrentHashMap<>();
    private static BlockPos clicked;
    private static int wait;
    private static boolean opened;
    private static int timer;

    public static void reset() {
        SEEN.clear();
        clicked = null;
    }

    public static void clicked(BlockPos pos) {
        Minecraft mc = Minecraft.getInstance();
        if (mc.level == null) return;
        BlockEntity be = mc.level.getBlockEntity(pos);
        if (be instanceof RandomizableContainerBlockEntity || be instanceof EnderChestBlockEntity) {
            clicked = pos.immutable();
            wait = 40;
            opened = false;
        }
    }

    public static void tick(Minecraft mc, Settings s) {
        remember(mc);
        if (s.chestEsp && s.chestContents && timer-- <= 0) {
            timer = 10;
            readWorld(mc);
        }
    }

    private static String key(Minecraft mc, BlockPos pos) {
        return mc.level.dimension().location() + "|" + pos.asLong();
    }

    /** Друга половина подвійної скрині або null. */
    private static BlockPos other(BlockState state, BlockPos pos) {
        if (!(state.getBlock() instanceof ChestBlock) || state.getValue(ChestBlock.TYPE) == ChestType.SINGLE) return null;
        return pos.relative(ChestBlock.getConnectedDirection(state));
    }

    private static void remember(Minecraft mc) {
        if (clicked == null) return;
        AbstractContainerMenu menu = mc.player.containerMenu;
        if (menu instanceof ChestMenu || menu instanceof ShulkerBoxMenu) {
            opened = true;
            List<ItemStack> items = new ArrayList<>();
            for (int i = 0; i < menu.slots.size() - 36; i++) {
                ItemStack stack = menu.getSlot(i).getItem();
                if (!stack.isEmpty()) items.add(stack.copy());
            }
            SEEN.put(key(mc, clicked), items);
            BlockPos half = other(mc.level.getBlockState(clicked), clicked);
            if (half != null) SEEN.put(key(mc, half), items);
        } else if (opened || --wait <= 0) {
            clicked = null;
        }
    }

    /** Одиночна гра: читаємо копію даних, лут у нових скринях не чіпаємо. */
    private static void readWorld(Minecraft mc) {
        MinecraftServer server = mc.getSingleplayerServer();
        BlockPos pos = Finder.lookedChest(mc);
        if (server == null || pos == null) return;
        String key = key(mc, pos);
        var dimension = mc.level.dimension();
        server.execute(() -> {
            ServerLevel level = server.getLevel(dimension);
            if (level == null || !level.isLoaded(pos)) return;
            List<ItemStack> items = new ArrayList<>();
            if (!read(level, pos, items)) return;
            BlockPos half = other(level.getBlockState(pos), pos);
            if (half != null && !read(level, half, items)) return;
            SEEN.put(key, items);
        });
    }

    private static boolean read(ServerLevel level, BlockPos pos, List<ItemStack> out) {
        if (!(level.getBlockEntity(pos) instanceof RandomizableContainerBlockEntity be)) return false;
        CompoundTag tag = be.saveWithoutMetadata();
        if (tag.contains("LootTable")) return false; // лут ще не згенерований
        NonNullList<ItemStack> list = NonNullList.withSize(be.getContainerSize(), ItemStack.EMPTY);
        ContainerHelper.loadAllItems(tag, list);
        for (ItemStack stack : list) {
            if (!stack.isEmpty()) out.add(stack);
        }
        return true;
    }

    public static void render(GuiGraphics g) {
        Minecraft mc = Minecraft.getInstance();
        BlockPos pos = Finder.lookedChest(mc);
        if (pos == null) return;
        List<ItemStack> items = SEEN.get(key(mc, pos));

        // однакові предмети складаємо в один значок
        List<ItemStack> merged = new ArrayList<>();
        if (items != null) {
            next:
            for (ItemStack stack : items) {
                for (ItemStack have : merged) {
                    if (ItemStack.isSameItemSameTags(have, stack)) {
                        have.grow(stack.getCount());
                        continue next;
                    }
                }
                merged.add(stack.copy());
            }
        }

        int x = g.guiWidth() / 2 - 81;
        int y = g.guiHeight() / 2 + 20;
        int rows = Math.max(1, (merged.size() + 8) / 9);
        g.fill(x - 4, y - 14, x + 166, y + rows * 18 + 2, 0xC0081020);
        String title = items == null ? "Невідомо: ще не відкривав" : merged.isEmpty() ? "Порожня" : "Вміст скрині";
        g.drawString(mc.font, title, x, y - 10, Hud.accent(0));
        for (int i = 0; i < merged.size(); i++) {
            int ix = x + i % 9 * 18;
            int iy = y + i / 9 * 18;
            g.renderItem(merged.get(i), ix, iy);
            g.renderItemDecorations(mc.font, merged.get(i), ix, iy);
        }
    }
}
