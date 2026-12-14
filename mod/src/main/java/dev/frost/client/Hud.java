package dev.frost.client;

import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.client.multiplayer.PlayerInfo;
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.util.Mth;
import net.minecraft.world.entity.LivingEntity;
import net.minecraft.world.item.Items;

import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import java.util.Locale;

public final class Hud {
    private static final int PANEL = 0x90081020;

    public static int accent(int offset) {
        if (!Settings.INSTANCE.rainbow) return 0xFF5AB4FF;
        float hue = ((System.currentTimeMillis() + offset * 120L) % 4000L) / 4000f;
        return 0xFF000000 | Mth.hsvToRgb(hue, 0.55f, 1f);
    }

    public static void render(GuiGraphics g) {
        Minecraft mc = Minecraft.getInstance();
        Settings s = Settings.INSTANCE;
        LocalPlayer p = mc.player;
        if (p == null || mc.options.hideGui || mc.options.renderDebug) return;
        int w = g.guiWidth();
        int h = g.guiHeight();

        if (s.vignette) {
            g.fillGradient(0, 0, w, h / 4, 0x70102850, 0x00102850);
            g.fillGradient(0, h - h / 4, w, h, 0x00102850, 0x70102850);
        }
        if (s.crosshair && mc.screen == null) Extras.crosshair(g);
        if (!s.hud) return;
        if (s.keystrokes) Extras.keystrokes(g);
        if (s.radar) Finder.radar(g);
        if (s.chestEsp && s.chestContents && mc.screen == null) ChestMemory.render(g);
        if (s.deathPoint) Extras.deathText(g);
        Font font = mc.font;

        // водяний знак
        String title = "FROST CLIENT";
        PlayerInfo info = p.connection.getPlayerInfo(p.getUUID());
        String stats = mc.getFps() + " fps  |  " + (info == null ? 0 : info.getLatency()) + " ms";
        int boxW = Math.max(font.width(title), font.width(stats)) + 14;
        g.fill(4, 4, 4 + boxW, 30, PANEL);
        g.fill(4, 4, 6, 30, accent(0));
        g.drawString(font, title, 11, 8, accent(0));
        g.drawString(font, stats, 11, 19, 0xFFC8D4E6);

        // список увімкнених функцій праворуч
        List<String> on = new ArrayList<>();
        if (s.killAura) on.add("KillAura");
        if (s.xray) on.add("XRay");
        if (s.playerEsp) on.add("PlayerESP");
        if (s.chestEsp) on.add("ChestESP");
        if (s.fpsBoost) on.add("FPSBoost");
        if (s.autoTotem) on.add("AutoTotem");
        if (s.autoSprint) on.add("AutoSprint");
        if (s.snow) on.add("Snow");
        if (s.blackSky) on.add("BlackSky");
        if (s.fullbright) on.add("Fullbright");
        if (s.noRain) on.add("NoRain");
        if (s.forceNight) on.add("Night");
        if (s.trail) on.add("Trail");
        on.sort(Comparator.comparingInt((String name) -> font.width(name)).reversed());
        int y = 4;
        for (int i = 0; i < on.size(); i++) {
            int tw = font.width(on.get(i));
            g.fill(w - tw - 12, y, w - 2, y + 12, PANEL);
            g.fill(w - 2, y, w, y + 12, accent(i));
            g.drawString(font, on.get(i), w - tw - 7, y + 2, accent(i));
            y += 12;
        }

        // координати, тотеми, міцність броні
        int totems = p.getInventory().countItem(Items.TOTEM_OF_UNDYING);
        String pos = String.format(Locale.ROOT, "XYZ %.1f / %.1f / %.1f  %s",
                p.getX(), p.getY(), p.getZ(), p.getDirection().getName().toUpperCase(Locale.ROOT));
        g.drawString(font, pos, 6, h - 12, 0xFFE0ECFA);
        g.drawString(font, "Тотеми: " + totems, 6, h - 23, totems > 0 ? 0xFFFFD35A : 0xFFFF6B6B);
        int ax = w / 2 + 96;
        for (int i = 3; i >= 0; i--) {
            var stack = p.getInventory().armor.get(i);
            if (stack.isEmpty()) continue;
            g.renderItem(stack, ax, h - 20);
            g.renderItemDecorations(font, stack, ax, h - 20);
            ax += 18;
        }

        if (s.targetHud && Combat.target != null && Combat.target.isAlive()) {
            targetHud(g, font, Combat.target, w / 2 + 14, h / 2 + 14);
        }
    }

    private static void targetHud(GuiGraphics g, Font font, LivingEntity t, int x, int y) {
        String name = t.getName().getString();
        int width = Math.max(110, font.width(name) + 12);
        float ratio = Mth.clamp(t.getHealth() / t.getMaxHealth(), 0f, 1f);
        g.fill(x, y, x + width, y + 34, PANEL);
        g.drawString(font, name, x + 6, y + 5, 0xFFFFFFFF);
        g.drawString(font, String.format(Locale.ROOT, "%.1f HP", t.getHealth()), x + 6, y + 16, 0xFFC8D4E6);
        g.fill(x + 6, y + 27, x + width - 6, y + 30, 0xFF25314A);
        g.fill(x + 6, y + 27, x + 6 + (int) ((width - 12) * ratio), y + 30, accent(0));
    }
}
