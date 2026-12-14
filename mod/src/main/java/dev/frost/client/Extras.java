package dev.frost.client;

import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.core.BlockPos;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.phys.BlockHitResult;
import net.minecraft.world.phys.HitResult;

import java.util.ArrayDeque;
import java.util.Deque;

/** Клавіші та CPS, приціл, точка смерті, авто-інструмент. */
public final class Extras {
    private static final Deque<Long> LEFT = new ArrayDeque<>();
    private static final Deque<Long> RIGHT = new ArrayDeque<>();
    private static BlockPos death;
    private static String deathDimension;
    private static boolean wasDead;

    public static void click(int button) {
        if (button == 0) LEFT.add(System.currentTimeMillis());
        if (button == 1) RIGHT.add(System.currentTimeMillis());
    }

    private static int cps(Deque<Long> clicks) {
        long limit = System.currentTimeMillis() - 1000;
        while (!clicks.isEmpty() && clicks.peekFirst() < limit) clicks.pollFirst();
        return clicks.size();
    }

    /** Точка смерті тільки в тому ж вимірі. */
    public static BlockPos death() {
        Minecraft mc = Minecraft.getInstance();
        if (death == null || mc.level == null
                || !mc.level.dimension().location().toString().equals(deathDimension)) return null;
        return death;
    }

    public static void tick(Minecraft mc, Settings s) {
        LocalPlayer p = mc.player;
        boolean dead = p.isDeadOrDying();
        if (dead && !wasDead) {
            death = p.blockPosition();
            deathDimension = mc.level.dimension().location().toString();
        }
        wasDead = dead;
        if (death() != null && !dead && death.distSqr(p.blockPosition()) < 9) death = null; // дійшов

        if (s.autoTool && mc.screen == null && mc.options.keyAttack.isDown() && !p.getAbilities().instabuild
                && mc.hitResult instanceof BlockHitResult hit && hit.getType() == HitResult.Type.BLOCK) {
            BlockState state = mc.level.getBlockState(hit.getBlockPos());
            int best = p.getInventory().selected;
            float speed = p.getInventory().getItem(best).getDestroySpeed(state);
            for (int i = 0; i < 9; i++) {
                float other = p.getInventory().getItem(i).getDestroySpeed(state);
                if (other > speed) {
                    speed = other;
                    best = i;
                }
            }
            p.getInventory().selected = best;
        }
    }

    public static void deathText(GuiGraphics g) {
        Minecraft mc = Minecraft.getInstance();
        BlockPos d = death();
        if (d == null) return;
        String text = "Смерть: " + d.getX() + " " + d.getY() + " " + d.getZ() + "  ("
                + (int) Math.sqrt(d.distSqr(mc.player.blockPosition())) + " м)";
        g.drawString(mc.font, text, 6, g.guiHeight() - 34, 0xFFFF9090);
    }

    public static void crosshair(GuiGraphics g) {
        int x = g.guiWidth() / 2;
        int y = g.guiHeight() / 2;
        int c = Hud.accent(0);
        g.fill(x - 6, y, x - 2, y + 1, c);
        g.fill(x + 3, y, x + 7, y + 1, c);
        g.fill(x, y - 6, x + 1, y - 2, c);
        g.fill(x, y + 3, x + 1, y + 7, c);
        g.fill(x, y, x + 1, y + 1, 0xFFFFFFFF);
    }

    public static void keystrokes(GuiGraphics g) {
        Minecraft mc = Minecraft.getInstance();
        int x = g.guiWidth() - 68;
        int y = g.guiHeight() - 92;
        key(g, "W", x + 21, y, 20, mc.options.keyUp.isDown());
        key(g, "A", x, y + 21, 20, mc.options.keyLeft.isDown());
        key(g, "S", x + 21, y + 21, 20, mc.options.keyDown.isDown());
        key(g, "D", x + 42, y + 21, 20, mc.options.keyRight.isDown());
        key(g, "ЛКМ " + cps(LEFT), x, y + 42, 31, mc.options.keyAttack.isDown());
        key(g, "ПКМ " + cps(RIGHT), x + 32, y + 42, 30, mc.options.keyUse.isDown());
        key(g, "───", x, y + 63, 62, mc.options.keyJump.isDown());
    }

    private static void key(GuiGraphics g, String label, int x, int y, int width, boolean down) {
        g.fill(x, y, x + width, y + 20, down ? 0xC0FFFFFF : 0x90081020);
        g.drawCenteredString(Minecraft.getInstance().font, label, x + width / 2, y + 6, down ? 0x101828 : 0xFFFFFF);
    }
}
