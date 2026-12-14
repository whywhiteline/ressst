package dev.frost.client;

import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.client.multiplayer.ServerData;
import net.minecraft.client.server.IntegratedServer;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Direction;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.tags.BlockTags;
import net.minecraft.world.item.BlockItem;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.level.block.BarrelBlock;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.ChestBlock;
import net.minecraft.world.level.block.EnderChestBlock;
import net.minecraft.world.level.block.ShulkerBoxBlock;
import net.minecraft.world.level.block.TrappedChestBlock;
import net.minecraft.world.level.block.entity.BlockEntity;
import net.minecraft.world.level.block.entity.RandomizableContainerBlockEntity;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.block.state.properties.ChestType;

import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.ConcurrentHashMap;

/**
 * Чия скриня. Точно відомо тільки про свої та про нерозграбовані в одиночному світі.
 * Сервер не каже клієнту, хто поставив скриню, тому інакше це здогад за блоками поруч.
 */
public final class ChestMemory {
    public enum Kind {
        MINE("Твоя скриня", 0x40A0FF),
        WORLD("Від гри (ще не відкрита)", 0x40E080),
        LIKELY_WORLD("Схоже, від гри", 0x90E060),
        LIKELY_PLAYER("Схоже, поставив гравець", 0xFF5060),
        UNKNOWN("Невідомо чия", 0xFFA020);

        final String label;
        final int color;

        Kind(String label, int color) {
            this.label = label;
            this.color = color;
        }
    }

    private static final Set<Block> STRUCTURE = Set.of(
            Blocks.SPAWNER, Blocks.MOSSY_COBBLESTONE, Blocks.MOSSY_STONE_BRICKS, Blocks.CRACKED_STONE_BRICKS,
            Blocks.CHISELED_STONE_BRICKS, Blocks.END_PORTAL_FRAME, Blocks.COBWEB, Blocks.RAIL,
            Blocks.SUSPICIOUS_SAND, Blocks.SUSPICIOUS_GRAVEL, Blocks.CHISELED_SANDSTONE, Blocks.BLUE_TERRACOTTA,
            Blocks.GILDED_BLACKSTONE, Blocks.NETHER_BRICKS, Blocks.PURPUR_BLOCK, Blocks.END_STONE_BRICKS,
            Blocks.PRISMARINE, Blocks.SCULK, Blocks.REINFORCED_DEEPSLATE);
    private static final Set<Block> PLAYER = Set.of(
            Blocks.CRAFTING_TABLE, Blocks.FURNACE, Blocks.BLAST_FURNACE, Blocks.ENCHANTING_TABLE,
            Blocks.ANVIL, Blocks.HOPPER, Blocks.BEACON, Blocks.REDSTONE_WIRE);

    private static final Map<BlockPos, Kind> CACHE = new HashMap<>();
    private static final Set<BlockPos> UNTOUCHED = ConcurrentHashMap.newKeySet();
    private static BlockPos placing;
    private static int placingTicks;
    private static int age;
    private static float fade;
    private static long lastFrame;

    public static void reset() {
        CACHE.clear();
        UNTOUCHED.clear();
        placing = null;
    }

    /** Правий клік по блоку: можливо, ти саме ставиш скриню. */
    public static void clicked(BlockPos pos, Direction face, ItemStack held) {
        Minecraft mc = Minecraft.getInstance();
        if (mc.level == null || face == null || !(held.getItem() instanceof BlockItem item) || !isStorage(item.getBlock())) return;
        placing = mc.level.getBlockState(pos).canBeReplaced() ? pos.immutable() : pos.relative(face);
        // якщо там уже стоїть скриня, то це відкривання, а не встановлення
        if (isStorage(mc.level.getBlockState(placing).getBlock())) placing = null;
        placingTicks = 10;
    }

    private static boolean isStorage(Block block) {
        return block instanceof ChestBlock || block instanceof ShulkerBoxBlock
                || block instanceof BarrelBlock || block instanceof EnderChestBlock;
    }

    private static String key(Minecraft mc, BlockPos pos) {
        ServerData server = mc.getCurrentServer();
        String where = server != null ? server.ip
                : mc.getSingleplayerServer() != null ? mc.getSingleplayerServer().getWorldData().getLevelName() : "?";
        return where + "|" + mc.level.dimension().location() + "|" + pos.asLong();
    }

    public static void tick(Minecraft mc, Settings s) {
        if (placing != null) {
            if (isStorage(mc.level.getBlockState(placing).getBlock())) {
                List<String> mine = s.myChests;
                String key = key(mc, placing);
                if (!mine.contains(key)) mine.add(key);
                if (mine.size() > 500) mine.remove(0);
                Settings.save();
                CACHE.remove(placing);
                placing = null;
            } else if (--placingTicks <= 0) {
                placing = null;
            }
        }
        if (++age >= 600) { // раз на 30 секунд перевіряємо заново
            age = 0;
            CACHE.clear();
            UNTOUCHED.clear();
        }
        if (!s.chestEsp && !s.radar && !s.chestLabel) return;

        int budget = 2;
        BlockPos looked = Finder.lookedChest(mc);
        if (looked != null && !CACHE.containsKey(looked)) {
            classify(mc, s, looked);
        }
        List<BlockPos> chests = Finder.chests();
        for (int i = 0; i < Math.min(64, chests.size()) && budget > 0; i++) {
            if (!CACHE.containsKey(chests.get(i))) {
                classify(mc, s, chests.get(i));
                budget--;
            }
        }
    }

    private static void classify(Minecraft mc, Settings s, BlockPos pos) {
        if (s.myChests.contains(key(mc, pos))) {
            CACHE.put(pos, Kind.MINE);
            return;
        }
        askOwnWorld(mc, pos);
        Block self = mc.level.getBlockState(pos).getBlock();
        int world = 0;
        int player = self instanceof ShulkerBoxBlock || self instanceof EnderChestBlock ? 2 : 0;
        for (BlockPos near : BlockPos.betweenClosed(pos.offset(-5, -3, -5), pos.offset(5, 3, 5))) {
            BlockState state = mc.level.getBlockState(near);
            if (state.isAir()) continue;
            if (STRUCTURE.contains(state.getBlock())) {
                world++;
            } else if (PLAYER.contains(state.getBlock()) || state.is(BlockTags.BEDS) || state.is(BlockTags.ALL_SIGNS)) {
                player++;
            }
        }
        // у селах теж є ліжка й печі, тому для "гравця" треба кілька ознак і жодних структур
        Kind kind = world >= 3 ? Kind.LIKELY_WORLD : player >= 2 && world == 0 ? Kind.LIKELY_PLAYER : Kind.UNKNOWN;
        CACHE.put(pos, kind);
    }

    /** Одиночна гра: скриня з нерозкритим лутом точно створена грою. */
    private static void askOwnWorld(Minecraft mc, BlockPos pos) {
        IntegratedServer server = mc.getSingleplayerServer();
        if (server == null) return;
        var dimension = mc.level.dimension();
        server.execute(() -> {
            ServerLevel level = server.getLevel(dimension);
            if (level == null || !level.isLoaded(pos)) return;
            BlockEntity be = level.getBlockEntity(pos);
            if (be instanceof RandomizableContainerBlockEntity && be.saveWithoutMetadata().contains("LootTable")) {
                UNTOUCHED.add(pos);
            }
        });
    }

    public static Kind kind(BlockPos pos) {
        Kind kind = CACHE.getOrDefault(pos, Kind.UNKNOWN);
        return kind != Kind.MINE && UNTOUCHED.contains(pos) ? Kind.WORLD : kind;
    }

    public static int color(BlockPos pos) {
        return kind(pos).color;
    }

    public static String label(BlockPos pos) {
        return kind(pos).label;
    }

    /** "Звичайна скриня · подвійна" тощо: це видно з самого блока. */
    public static String describe(BlockPos pos) {
        BlockState state = Minecraft.getInstance().level.getBlockState(pos);
        Block block = state.getBlock();
        if (block instanceof EnderChestBlock) return "Ендер-скриня";
        if (block instanceof ShulkerBoxBlock) return "Шалкер";
        if (block instanceof BarrelBlock) return "Бочка";
        if (!(block instanceof ChestBlock)) return "Сховище";
        String name = block instanceof TrappedChestBlock ? "Скриня-пастка" : "Звичайна скриня";
        return name + (state.getValue(ChestBlock.TYPE) == ChestType.SINGLE ? " · одинарна" : " · подвійна");
    }

    /** Маленька плашка під прицілом, що плавно зʼявляється. */
    public static void render(GuiGraphics g) {
        Minecraft mc = Minecraft.getInstance();
        boolean editing = Layout.editing(); // при відкритому чаті показуємо зразок, щоб було що тягнути
        BlockPos pos = Finder.lookedChest(mc);
        long now = System.nanoTime();
        float dt = Math.min(0.1f, (now - lastFrame) / 1e9f);
        lastFrame = now;
        fade = Ui.approach(fade, pos == null && !editing ? 0f : 1f, dt, 12f);
        if (fade < 0.05f || (pos == null && !editing)) return;

        Kind kind = pos == null ? Kind.UNKNOWN : kind(pos);
        String type = pos == null ? "Звичайна скриня · одинарна" : describe(pos);
        String owner = pos == null ? "зразок плашки"
                : kind.label + " · " + (int) Math.sqrt(pos.distSqr(mc.player.blockPosition())) + " м";
        int w = Math.max(mc.font.width(type), mc.font.width(owner)) + 24;
        int x = g.guiWidth() / 2 - w / 2;
        int y = g.guiHeight() / 2 + 18 + (int) ((1f - fade) * 8);
        Layout.begin(g, "chest", x, y, w, 27);
        Ui.glass(g, x, y, w, 27, kind.color);
        Ui.round(g, x + 6, y + 6, 6, 6, 3, 0xFF000000 | kind.color);
        g.drawString(mc.font, type, x + 16, y + 5, 0xFFFFFFFF);
        g.drawString(mc.font, owner, x + 16, y + 16, 0xFFB8C6E0);
        Layout.end(g);
    }
}
