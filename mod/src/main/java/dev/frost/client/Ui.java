package dev.frost.client;

import net.minecraft.client.gui.GuiGraphics;

/** "Рідке скло": заокруглені панелі, відблиски та плавні переходи. */
public final class Ui {
    /** Плавно наближає current до target незалежно від FPS. */
    public static float approach(float current, float target, float dt, float speed) {
        return current + (target - current) * (1f - (float) Math.exp(-speed * dt));
    }

    public static int alpha(int color, float a) {
        int v = Math.max(0, Math.min(255, (int) (a * 255)));
        return v << 24 | color & 0xFFFFFF;
    }

    public static void round(GuiGraphics g, int x, int y, int w, int h, int radius, int color) {
        if (w <= 0 || h <= 0) return;
        int r = Math.min(radius, Math.min(w, h) / 2);
        for (int i = 0; i < r; i++) {
            double d = r - i - 0.5;
            int inset = (int) Math.round(r - Math.sqrt(r * r - d * d));
            g.fill(x + inset, y + i, x + w - inset, y + i + 1, color);
            g.fill(x + inset, y + h - i - 1, x + w - inset, y + h - i, color);
        }
        g.fill(x, y + r, x + w, y + h - r, color);
    }

    /** Напівпрозора панель з тінню, світлим краєм і відблиском, що повільно пробігає. */
    public static void glass(GuiGraphics g, int x, int y, int w, int h, int accent) {
        g.drawManaged(() -> {
            round(g, x - 1, y + 1, w + 2, h + 2, 9, 0x38000000);
            round(g, x, y, w, h, 8, alpha(accent, 0.28f));
            round(g, x + 1, y + 1, w - 2, h - 2, 7, 0xB40A1226);
            g.fillGradient(x + 7, y + 1, x + w - 7, y + Math.min(h - 2, 16), 0x2CFFFFFF, 0x00FFFFFF);
            float phase = (System.currentTimeMillis() % 3600L) / 3600f;
            int sheen = x + 8 + (int) (phase * Math.max(1, w - 40));
            g.fill(sheen, y + 1, sheen + 24, y + 2, 0x70FFFFFF);
        });
    }
}
