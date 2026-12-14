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
    private static final java.util.Map<String, Float> SLIDE = new java.util.HashMap<>();
    private static float targetFade;
    private static float shownHealth;
    private static LivingEntity lastTarget;
    private static long lastFrame;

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
        if (s.keystrokes) {
            Layout.begin(g, "keys", w - 68, h - 92, 62, 83);
            Extras.keystrokes(g);
            Layout.end(g);
        }
        if (s.radar) {
            Layout.begin(g, "radar", 4, 34, 160, 128);
            Finder.radar(g);
            Layout.end(g);
        }
        Layout.frame();
        if (s.chestLabel && (mc.screen == null || Layout.editing())) ChestMemory.render(g);
        if (s.deathPoint && (Extras.death() != null || Layout.editing())) {
            Layout.begin(g, "death", 6, h - 36, 150, 11);
            if (Extras.death() != null) Extras.deathText(g);
            else g.drawString(mc.font, "Смерть: x y z", 6, h - 34, 0xFFFF9090);
            Layout.end(g);
        }
        Font font = mc.font;
        long now = System.nanoTime();
        float dt = Math.min(0.1f, (now - lastFrame) / 1e9f);
        lastFrame = now;

        // водяний знак
        String title = "FROST CLIENT";
        PlayerInfo info = p.connection.getPlayerInfo(p.getUUID());
        String stats = mc.getFps() + " fps  |  " + (info == null ? 0 : info.getLatency()) + " ms";
        int boxW = Math.max(font.width(title), font.width(stats)) + 14;
        Layout.begin(g, "logo", 4, 4, boxW, 26);
        Ui.glass(g, 4, 4, boxW, 26, accent(0));
        g.drawString(font, title, 11, 8, accent(0));
        g.drawString(font, stats, 11, 19, 0xFFC8D4E6);
        Layout.end(g);

        // список функцій праворуч: кожна виїжджає та зникає плавно
        java.util.Map<String, Boolean> modules = new java.util.LinkedHashMap<>();
        modules.put("KillAura", s.killAura);
        modules.put("XRay", s.xray);
        modules.put("PlayerESP", s.playerEsp);
        modules.put("ChestESP", s.chestEsp);
        modules.put("FPSBoost", s.fpsBoost);
        modules.put("AutoTotem", s.autoTotem);
        modules.put("AutoSprint", s.autoSprint);
        modules.put("Snow", s.snow);
        modules.put("BlackSky", s.blackSky);
        modules.put("Fullbright", s.fullbright);
        modules.put("NoRain", s.noRain);
        modules.put("Night", s.forceNight);
        modules.put("Trail", s.trail);
        List<String> names = new ArrayList<>(modules.keySet());
        names.sort(Comparator.comparingInt((String name) -> font.width(name)).reversed());
        int widest = 0;
        int count = 0;
        for (String name : names) {
            if (modules.get(name)) {
                widest = Math.max(widest, font.width(name) + 14);
                count++;
            }
        }
        Layout.begin(g, "modules", w - Math.max(widest, 60) - 2, 4, Math.max(widest, 60) + 2, Math.max(1, count) * 13);
        float y = 4;
        int index = 0;
        for (String name : names) {
            float a = Ui.approach(SLIDE.getOrDefault(name, 0f), modules.get(name) ? 1f : 0f, dt, 11f);
            SLIDE.put(name, a);
            if (a < 0.03f) continue;
            int tw = font.width(name);
            int x = w - 3 - (int) ((tw + 12) * a);
            int iy = (int) y;
            int color = accent(index++);
            g.drawManaged(() -> {
                Ui.round(g, x, iy, tw + 12, 12, 5, 0xA00A1226);
                Ui.round(g, x + tw + 8, iy + 2, 2, 8, 1, color);
            });
            g.drawString(font, name, x + 5, iy + 2, color);
            y += 13 * a;
        }
        Layout.end(g);

        // координати, тотеми, міцність броні
        int totems = p.getInventory().countItem(Items.TOTEM_OF_UNDYING);
        String pos = String.format(Locale.ROOT, "XYZ %.1f / %.1f / %.1f  %s",
                p.getX(), p.getY(), p.getZ(), p.getDirection().getName().toUpperCase(Locale.ROOT));
        Layout.begin(g, "info", 6, h - 25, Math.max(font.width(pos), 60), 23);
        g.drawString(font, pos, 6, h - 12, 0xFFE0ECFA);
        g.drawString(font, "Тотеми: " + totems, 6, h - 23, totems > 0 ? 0xFFFFD35A : 0xFFFF6B6B);
        Layout.end(g);
        Layout.begin(g, "armor", w / 2 + 96, h - 20, 72, 18);
        int ax = w / 2 + 96;
        for (int i = 3; i >= 0; i--) {
            var stack = p.getInventory().armor.get(i);
            if (stack.isEmpty()) continue;
            g.renderItem(stack, ax, h - 20);
            g.renderItemDecorations(font, stack, ax, h - 20);
            ax += 18;
        }
        Layout.end(g);

        boolean has = s.targetHud && Combat.target != null && Combat.target.isAlive();
        if (has) {
            if (lastTarget != Combat.target) shownHealth = Combat.target.getHealth();
            lastTarget = Combat.target;
        }
        boolean sample = s.targetHud && Layout.editing(); // зразок для перетягування
        targetFade = Ui.approach(targetFade, has || sample ? 1f : 0f, dt, 10f);
        LivingEntity shown = sample ? p : lastTarget;
        if (targetFade > 0.05f && shown != null) {
            shownHealth = Ui.approach(shownHealth, shown.getHealth(), dt, 8f);
            int tx = w / 2 + 14 + (int) ((1f - targetFade) * 24);
            int tw = Math.max(110, font.width(shown.getName().getString()) + 16);
            Layout.begin(g, "target", tx, h / 2 + 50, tw, 36);
            targetHud(g, font, shown, tx, h / 2 + 50);
            Layout.end(g);
        }
        Layout.outlines(g);
    }

    private static void targetHud(GuiGraphics g, Font font, LivingEntity t, int x, int y) {
        String name = t.getName().getString();
        int width = Math.max(110, font.width(name) + 16);
        float ratio = Mth.clamp(shownHealth / t.getMaxHealth(), 0f, 1f);
        Ui.glass(g, x, y, width, 36, accent(0));
        g.drawString(font, name, x + 8, y + 6, 0xFFFFFFFF);
        g.drawString(font, String.format(Locale.ROOT, "%.1f HP", t.getHealth()), x + 8, y + 17, 0xFFC8D4E6);
        g.drawManaged(() -> {
            Ui.round(g, x + 8, y + 28, width - 16, 4, 2, 0xFF25314A);
            Ui.round(g, x + 8, y + 28, (int) ((width - 16) * ratio), 4, 2, accent(0));
        });
    }
}
