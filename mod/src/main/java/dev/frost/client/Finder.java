package dev.frost.client;

import com.mojang.blaze3d.systems.RenderSystem;
import com.mojang.blaze3d.vertex.BufferBuilder;
import com.mojang.blaze3d.vertex.DefaultVertexFormat;
import com.mojang.blaze3d.vertex.PoseStack;
import com.mojang.blaze3d.vertex.Tesselator;
import com.mojang.blaze3d.vertex.VertexFormat;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.client.renderer.GameRenderer;
import net.minecraft.core.BlockPos;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.entity.BarrelBlockEntity;
import net.minecraft.world.level.block.entity.BlockEntity;
import net.minecraft.world.level.block.entity.ChestBlockEntity;
import net.minecraft.world.level.block.entity.EnderChestBlockEntity;
import net.minecraft.world.level.block.entity.ShulkerBoxBlockEntity;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.chunk.LevelChunk;
import net.minecraft.world.level.chunk.LevelChunkSection;
import net.minecraft.world.phys.AABB;
import net.minecraft.world.phys.Vec3;
import org.joml.Matrix4f;

import java.util.ArrayList;
import java.util.Comparator;
import java.util.HashSet;
import java.util.List;
import java.util.Locale;
import java.util.Set;

/** X-Ray вибраних блоків, ESP гравців і скринь, список найближчих. */
public final class Finder {
    private static final int LIMIT = 1500;

    private record Found(BlockPos pos, int color) {}

    private static List<Found> blocks = new ArrayList<>();
    private static List<Found> pending = new ArrayList<>();
    private static final List<BlockPos> chests = new ArrayList<>();
    private static int step;
    private static int timer;

    private static final Set<Block> wanted = new HashSet<>();
    private static List<String> wantedIds = new ArrayList<>();

    /** Позиції знайдених скринь, найближчі першими. */
    public static List<BlockPos> chests() {
        return chests;
    }

    public static void rescan(Minecraft mc) {
        chests.clear();
        scanChests(mc);
    }

    public static void reset() {
        ChestMemory.reset();
        blocks = new ArrayList<>();
        pending = new ArrayList<>();
        chests.clear();
        step = 0;
    }

    public static void tick(Minecraft mc, Settings s) {
        if (s.xray) scanBlocks(mc, s);
        else if (!blocks.isEmpty() || step != 0) {
            blocks = new ArrayList<>();
            pending = new ArrayList<>();
            step = 0;
        }
        if (timer-- <= 0) {
            timer = 20;
            chests.clear();
            if (s.chestEsp || s.radar || s.chestLabel) scanChests(mc);
        }
    }

    /** Сканує по кілька чанків за тік, щоб гра не підвисала. */
    private static void scanBlocks(Minecraft mc, Settings s) {
        // список блоків перераховуємо тільки коли він змінився
        if (!wantedIds.equals(s.xrayBlocks)) {
            wantedIds = new ArrayList<>(s.xrayBlocks);
            wanted.clear();
            for (Block block : BuiltInRegistries.BLOCK) {
                if (wantedIds.contains(BuiltInRegistries.BLOCK.getKey(block).toString())) wanted.add(block);
            }
            blocks = new ArrayList<>();
            pending = new ArrayList<>();
            step = 0;
        }
        int radius = (int) Math.ceil(s.xrayRadius / 16.0);
        int side = radius * 2 + 1;
        BlockPos center = mc.player.blockPosition();
        double maxDist = s.xrayRadius * s.xrayRadius;

        for (int n = 0; n < 4 && !wanted.isEmpty(); n++) {
            if (step >= side * side) break;
            int cx = (center.getX() >> 4) - radius + step % side;
            int cz = (center.getZ() >> 4) - radius + step / side;
            step++;
            if (!mc.level.getChunkSource().hasChunk(cx, cz)) continue;
            if (pending.size() > LIMIT) trim(center);
            LevelChunk chunk = mc.level.getChunk(cx, cz);
            LevelChunkSection[] sections = chunk.getSections();
            for (int i = 0; i < sections.length; i++) {
                LevelChunkSection section = sections[i];
                if (section.hasOnlyAir() || !section.maybeHas(state -> wanted.contains(state.getBlock()))) continue;
                int baseY = mc.level.getSectionYFromSectionIndex(i) << 4;
                if (Math.abs(baseY + 8 - center.getY()) > s.xrayRadius + 8) continue;
                if (pending.size() > LIMIT * 4) trim(center);
                for (int x = 0; x < 16; x++) {
                    for (int y = 0; y < 16; y++) {
                        for (int z = 0; z < 16; z++) {
                            BlockState state = section.getBlockState(x, y, z);
                            if (!wanted.contains(state.getBlock())) continue;
                            BlockPos pos = new BlockPos((cx << 4) + x, baseY + y, (cz << 4) + z);
                            if (pos.distSqr(center) <= maxDist) {
                                pending.add(new Found(pos, color(state)));
                            }
                        }
                    }
                }
            }
        }
        if (step >= side * side || wanted.isEmpty()) {
            trim(center);
            blocks = pending;
            pending = new ArrayList<>();
            step = 0;
        }
    }

    /** Залишає тільки найближчі LIMIT блоків. */
    private static void trim(BlockPos center) {
        pending.sort(Comparator.comparingDouble((Found f) -> f.pos().distSqr(center)));
        if (pending.size() > LIMIT) pending.subList(LIMIT, pending.size()).clear();
    }

    /** Найближча до прицілу скриня (крізь стіни), або null. */
    public static BlockPos lookedChest(Minecraft mc) {
        Vec3 eye = mc.player.getEyePosition();
        Vec3 look = mc.player.getViewVector(1f);
        BlockPos best = null;
        double bestDot = 0.97;
        for (BlockPos pos : chests) {
            double dot = Vec3.atCenterOf(pos).subtract(eye).normalize().dot(look);
            if (dot > bestDot) {
                bestDot = dot;
                best = pos;
            }
        }
        return best;
    }

    /** Колір рамки = колір блока на карті; для руд підібрані яскраві. */
    private static int color(BlockState state) {
        String id = BuiltInRegistries.BLOCK.getKey(state.getBlock()).getPath();
        if (id.contains("diamond")) return 0x35F0FF;
        if (id.contains("emerald")) return 0x30FF70;
        if (id.contains("gold")) return 0xFFD030;
        if (id.contains("redstone")) return 0xFF3030;
        if (id.contains("lapis")) return 0x3060FF;
        if (id.contains("debris")) return 0xC070FF;
        if (id.contains("iron")) return 0xE8B090;
        int map = state.getBlock().defaultMapColor().col;
        return map == 0 ? 0xFFFFFF : map;
    }

    private static void scanChests(Minecraft mc) {
        BlockPos center = mc.player.blockPosition();
        int radius = Math.min(mc.options.getEffectiveRenderDistance(), 8);
        for (int cx = (center.getX() >> 4) - radius; cx <= (center.getX() >> 4) + radius; cx++) {
            for (int cz = (center.getZ() >> 4) - radius; cz <= (center.getZ() >> 4) + radius; cz++) {
                if (!mc.level.getChunkSource().hasChunk(cx, cz)) continue;
                for (BlockEntity be : mc.level.getChunk(cx, cz).getBlockEntities().values()) {
                    if (be instanceof ChestBlockEntity || be instanceof EnderChestBlockEntity
                            || be instanceof ShulkerBoxBlockEntity || be instanceof BarrelBlockEntity) {
                        chests.add(be.getBlockPos());
                    }
                }
            }
        }
        chests.sort(Comparator.comparingDouble((BlockPos p) -> p.distSqr(center)));
    }

    public static void render(PoseStack pose, Vec3 camera) {
        Minecraft mc = Minecraft.getInstance();
        Settings s = Settings.INSTANCE;
        BlockPos death = s.deathPoint ? Extras.death() : null;
        if (mc.level == null || mc.player == null
                || !(s.xray || s.playerEsp || s.chestEsp || death != null)) return;

        RenderSystem.disableDepthTest();
        RenderSystem.depthMask(false);
        RenderSystem.enableBlend();
        RenderSystem.defaultBlendFunc();
        RenderSystem.setShader(GameRenderer::getPositionColorShader);
        BufferBuilder buf = Tesselator.getInstance().getBuilder();
        buf.begin(VertexFormat.Mode.DEBUG_LINES, DefaultVertexFormat.POSITION_COLOR);
        pose.pushPose();
        pose.translate(-camera.x, -camera.y, -camera.z);
        Matrix4f m = pose.last().pose();
        // лінії починаються трохи перед камерою, тобто від прицілу
        Vec3 from = camera.add(new Vec3(mc.gameRenderer.getMainCamera().getLookVector()));

        if (s.xray) {
            for (Found f : blocks) box(buf, m, new AABB(f.pos()), f.color());
        }
        if (s.chestEsp) {
            for (BlockPos pos : chests) {
                AABB b = new AABB(pos).deflate(0.06);
                int tint = ChestMemory.color(pos);
                box(buf, m, b, tint);
                if (s.tracers) line(buf, m, from, b.getCenter(), tint);
            }
        }
        if (s.playerEsp) {
            for (Player other : mc.level.players()) {
                if (other == mc.player || other.isSpectator()) continue;
                box(buf, m, other.getBoundingBox(), 0xFF4060);
                if (s.tracers) line(buf, m, from, other.getBoundingBox().getCenter(), 0xFF4060);
            }
        }
        if (death != null) {
            AABB b = new AABB(death);
            box(buf, m, b, 0xFFFFFF);
            line(buf, m, b.getCenter(), b.getCenter().add(0, 64, 0), 0xFFFFFF);
        }

        Tesselator.getInstance().end();
        pose.popPose();
        RenderSystem.disableBlend();
        RenderSystem.depthMask(true);
        RenderSystem.enableDepthTest();
    }

    private static void line(BufferBuilder buf, Matrix4f m, Vec3 a, Vec3 b, int c) {
        vertex(buf, m, a.x, a.y, a.z, c);
        vertex(buf, m, b.x, b.y, b.z, c);
    }

    private static void vertex(BufferBuilder buf, Matrix4f m, double x, double y, double z, int c) {
        buf.vertex(m, (float) x, (float) y, (float) z).color(c >> 16 & 255, c >> 8 & 255, c & 255, 220).endVertex();
    }

    private static void box(BufferBuilder buf, Matrix4f m, AABB b, int c) {
        double[] x = {b.minX, b.maxX};
        double[] y = {b.minY, b.maxY};
        double[] z = {b.minZ, b.maxZ};
        for (int i = 0; i < 2; i++) {
            for (int j = 0; j < 2; j++) {
                vertex(buf, m, x[0], y[i], z[j], c);
                vertex(buf, m, x[1], y[i], z[j], c);
                vertex(buf, m, x[i], y[0], z[j], c);
                vertex(buf, m, x[i], y[1], z[j], c);
                vertex(buf, m, x[i], y[j], z[0], c);
                vertex(buf, m, x[i], y[j], z[1], c);
            }
        }
    }

    public static void radar(GuiGraphics g) {
        Minecraft mc = Minecraft.getInstance();
        List<Player> players = new ArrayList<>(mc.level.players());
        players.remove(mc.player);
        players.removeIf(Player::isSpectator);
        players.sort(Comparator.comparingDouble((Player p) -> p.distanceToSqr(mc.player)));

        int y = 36;
        g.drawString(mc.font, "Nearby players", 6, y, Hud.accent(0));
        y += 10;
        if (players.isEmpty()) {
            g.drawString(mc.font, "none", 6, y, 0xFF8294B0);
            y += 10;
        }
        for (Player p : players.subList(0, Math.min(5, players.size()))) {
            g.drawString(mc.font, row(mc, p.getName().getString(), p.position()), 6, y, 0xFFFF8090);
            y += 10;
        }
        y += 4;
        g.drawString(mc.font, "Chests: " + chests.size(), 6, y, Hud.accent(2));
        y += 10;
        for (BlockPos pos : chests.subList(0, Math.min(5, chests.size()))) {
            g.drawString(mc.font, row(mc, ChestMemory.label(pos), Vec3.atCenterOf(pos)),
                    6, y, 0xFF000000 | ChestMemory.color(pos));
            y += 10;
        }
    }

    /** "назва  12 м →" зі стрілкою відносно того, куди дивишся. */
    private static String row(Minecraft mc, String name, Vec3 to) {
        Vec3 d = to.subtract(mc.player.position());
        double yaw = Math.toDegrees(Math.atan2(-d.x, d.z));
        double turn = ((yaw - mc.player.getYRot()) % 360 + 360) % 360;
        String[] arrows = {"↑", "↗", "→", "↘", "↓", "↙", "←", "↖"};
        return String.format(Locale.ROOT, " %s  %.0f m %s", name, d.length(), arrows[(int) Math.round(turn / 45) % 8]);
    }
}
