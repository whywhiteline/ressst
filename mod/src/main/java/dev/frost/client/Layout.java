package dev.frost.client;

import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.client.gui.screens.ChatScreen;

import java.util.LinkedHashMap;
import java.util.Map;

/** Переміщення елементів HUD: відкрий чат (T) і тягни мишкою. Права кнопка повертає на місце. */
public final class Layout {
    private record Box(int x, int y, int w, int h) {
        boolean contains(double px, double py) {
            return px >= x && px < x + w && py >= y && py < y + h;
        }
    }

    /** Де кожен елемент намальовано в цьому кадрі. */
    private static final Map<String, Box> BOXES = new LinkedHashMap<>();
    private static String dragging;
    private static double startX;
    private static double startY;
    private static int baseX;
    private static int baseY;
    private static final Map<String, int[]> APPLIED = new java.util.HashMap<>();

    public static boolean editing() {
        return Minecraft.getInstance().screen instanceof ChatScreen;
    }

    public static void frame() {
        BOXES.clear();
    }

    /** Зсуває все намальоване до end() туди, куди користувач перетягнув елемент. */
    public static void begin(GuiGraphics g, String id, int x, int y, int w, int h) {
        int[] saved = Settings.INSTANCE.hudPos.getOrDefault(id, new int[]{0, 0});
        // не даємо елементу вилізти за екран (наприклад, після зміни розміру вікна)
        int dx = Math.max(-x, Math.min(saved[0], g.guiWidth() - w - x));
        int dy = Math.max(-y, Math.min(saved[1], g.guiHeight() - h - y));
        APPLIED.put(id, new int[]{dx, dy});
        BOXES.put(id, new Box(x + dx, y + dy, w, h));
        g.pose().pushPose();
        g.pose().translate(dx, dy, 0);
    }

    public static void end(GuiGraphics g) {
        g.pose().popPose();
    }

    /** Рамки навколо елементів, поки відкритий чат. */
    public static void outlines(GuiGraphics g) {
        if (!editing()) return;
        for (Map.Entry<String, Box> e : BOXES.entrySet()) {
            Box b = e.getValue();
            int c = e.getKey().equals(dragging) ? 0xFFFFFFFF : Ui.alpha(Hud.accent(0), 0.8f);
            g.fill(b.x() - 1, b.y() - 1, b.x() + b.w() + 1, b.y(), c);
            g.fill(b.x() - 1, b.y() + b.h(), b.x() + b.w() + 1, b.y() + b.h() + 1, c);
            g.fill(b.x() - 1, b.y(), b.x(), b.y() + b.h(), c);
            g.fill(b.x() + b.w(), b.y(), b.x() + b.w() + 1, b.y() + b.h(), c);
        }
        g.drawCenteredString(Minecraft.getInstance().font, "Тягни елементи мишкою · права кнопка скидає",
                g.guiWidth() / 2, 4, 0xFFFFFFFF);
    }

    public static boolean press(double mouseX, double mouseY, int button) {
        String hit = null;
        for (Map.Entry<String, Box> e : BOXES.entrySet()) {
            if (e.getValue().contains(mouseX, mouseY)) hit = e.getKey(); // верхній виграє
        }
        if (hit == null) return false;
        if (button == 1) {
            Settings.INSTANCE.hudPos.remove(hit);
            Settings.save();
            return true;
        }
        if (button != 0) return false;
        dragging = hit;
        startX = mouseX;
        startY = mouseY;
        int[] now = APPLIED.getOrDefault(hit, new int[]{0, 0});
        baseX = now[0];
        baseY = now[1];
        return true;
    }

    public static boolean drag(double mouseX, double mouseY) {
        if (dragging == null) return false;
        Settings.INSTANCE.hudPos.put(dragging,
                new int[]{baseX + (int) (mouseX - startX), baseY + (int) (mouseY - startY)});
        return true;
    }

    public static boolean release() {
        if (dragging == null) return false;
        dragging = null;
        Settings.save();
        return true;
    }
}
