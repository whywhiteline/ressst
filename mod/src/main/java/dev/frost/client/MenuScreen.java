package dev.frost.client;

import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.network.chat.Component;
import net.minecraft.util.Mth;

import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.function.BooleanSupplier;
import java.util.function.Consumer;
import java.util.function.DoubleConsumer;
import java.util.function.DoubleSupplier;

public class MenuScreen extends Screen {
    private static final int ROW = 15;
    private static final int HEADER = 20;

    /** Рядок меню: перемикач (toggle != null) або повзунок. */
    private record Entry(String name, BooleanSupplier on, Consumer<Boolean> toggle,
                         DoubleSupplier value, DoubleConsumer set, double min, double max, double step) {}

    private record Column(String title, List<Entry> entries) {}

    private static final Blur blur = new Blur(); // один на всю гру
    private final List<Column> columns = new ArrayList<>();
    private Entry dragging;
    private int dragX;
    private float open;
    private boolean closing;
    private long lastFrame = System.nanoTime();
    /** Стан анімацій рядка: [0] наведення, [1] перемикач. */
    private final java.util.Map<Entry, float[]> anim = new java.util.IdentityHashMap<>();
    /** "Крапля" підсвітки в кожній колонці: [0] y верху, [1] y низу, [2] видимість. */
    private final float[][] blob = new float[4][3];

    public MenuScreen() {
        super(Component.literal("Frost Client"));
        Settings s = Settings.INSTANCE;
        columns.add(new Column("Combat", List.of(
                toggle("KillAura [R]", () -> s.killAura, v -> s.killAura = v),
                slider("Range", () -> s.auraRange, v -> s.auraRange = v, 2, 4.5, 0.1),
                toggle("Players", () -> s.auraPlayers, v -> s.auraPlayers = v),
                toggle("Hostile mobs", () -> s.auraMobs, v -> s.auraMobs = v),
                toggle("Animals", () -> s.auraAnimals, v -> s.auraAnimals = v),
                slider("Field of view", () -> s.auraFov, v -> s.auraFov = v, 30, 360, 10),
                toggle("Multi-target", () -> s.auraMulti, v -> s.auraMulti = v),
                toggle("Rotate camera", () -> s.auraRotate, v -> s.auraRotate = v),
                action("Legit preset", () -> Combat.preset(s, false)),
                action("Rage preset", () -> Combat.preset(s, true)),
                toggle("Auto Totem", () -> s.autoTotem, v -> s.autoTotem = v),
                slider("Trigger at HP", () -> s.totemHealth, v -> s.totemHealth = v, 2, 20, 1))));
        columns.add(new Column("Visuals", List.of(
                toggle("Shaders*", () -> s.shadersEnabled, v -> { Settings.setShadersEnabled(v); Settings.save(); }),
                toggle("Snow", () -> s.snow, v -> s.snow = v),
                slider("Snow amount", () -> s.snowAmount, v -> s.snowAmount = v, 1, 60, 1),
                toggle("Black sky", () -> s.blackSky, v -> s.blackSky = v),
                toggle("No rain", () -> s.noRain, v -> s.noRain = v),
                toggle("Permanent night", () -> s.forceNight, v -> s.forceNight = v),
                toggle("Fullbright", () -> s.fullbright, v -> s.fullbright = v),
                toggle("Trail", () -> s.trail, v -> s.trail = v),
                toggle("Hit effects", () -> s.hitEffects, v -> s.hitEffects = v),
                toggle("Vignette", () -> s.vignette, v -> s.vignette = v))));
        columns.add(new Column("World / ESP", List.of(
                toggle("X-Ray", () -> s.xray, v -> s.xray = v),
                action("Select blocks...", () -> minecraft.setScreen(new BlockScreen(this))),
                slider("Radius", () -> s.xrayRadius, v -> s.xrayRadius = v, 16, 96, 8),
                toggle("Player ESP", () -> s.playerEsp, v -> s.playerEsp = v),
                toggle("Chest ESP", () -> s.chestEsp, v -> s.chestEsp = v),
                toggle("Chest labels", () -> s.chestLabel, v -> s.chestLabel = v),
                action("3D chest view", () -> minecraft.setScreen(new ChestViewScreen(this))),
                toggle("Tracers", () -> s.tracers, v -> s.tracers = v),
                toggle("Nearby list", () -> s.radar, v -> s.radar = v),
                toggle("Death point", () -> s.deathPoint, v -> s.deathPoint = v))));
        columns.add(new Column("Other", List.of(
                toggle("FPS boost", () -> s.fpsBoost, v -> s.fpsBoost = v),
                toggle("Ultra FPS", () -> s.fpsUltra, v -> s.fpsUltra = v),
                slider("Boost chunks", () -> s.boostDistance, v -> s.boostDistance = v, 2, 12, 1),
                slider("Cull distance", () -> s.cullDistance, v -> s.cullDistance = v, 16, 96, 8),
                toggle("Keystrokes + CPS", () -> s.keystrokes, v -> s.keystrokes = v),
                toggle("Custom crosshair", () -> s.crosshair, v -> s.crosshair = v),
                toggle("Auto tool", () -> s.autoTool, v -> s.autoTool = v),
                toggle("HUD", () -> s.hud, v -> s.hud = v),
                toggle("Target HUD", () -> s.targetHud, v -> s.targetHud = v),
                toggle("Rainbow", () -> s.rainbow, v -> s.rainbow = v),
                toggle("Auto sprint", () -> s.autoSprint, v -> s.autoSprint = v),
                toggle("Zoom [C]", () -> s.zoom, v -> s.zoom = v),
                slider("Blur", () -> s.blurRadius, v -> s.blurRadius = v, 0, 24, 1),
                slider("Dim amount", () -> s.dim, v -> s.dim = v, 0, 0.8, 0.05))));
    }

    private static Entry toggle(String name, BooleanSupplier on, Consumer<Boolean> set) {
        return new Entry(name, on, set, null, null, 0, 0, 0);
    }

    /** Кнопка: рядок без стану й без значення. */
    private static Entry action(String name, Runnable run) {
        return new Entry(name, null, v -> run.run(), null, null, 0, 0, 0);
    }

    private static Entry slider(String name, DoubleSupplier value, DoubleConsumer set, double min, double max, double step) {
        return new Entry(name, null, null, value, set, min, max, step);
    }

    private int columnWidth() {
        return Math.min(125, (width - 32) / columns.size());
    }

    private int columnX(int i) {
        int total = columns.size() * columnWidth() + (columns.size() - 1) * 8;
        return (width - total) / 2 + i * (columnWidth() + 8);
    }

    private int maxRows() {
        return columns.stream().mapToInt(col -> col.entries().size()).max().orElse(1);
    }

    /** Рядки стискаються, якщо вікно низьке. */
    private int row() {
        return Math.min(ROW, (height - HEADER - 20) / maxRows());
    }

    private int top() {
        return Math.max(2, (height - HEADER - maxRows() * row() - 14) / 2);
    }

    @Override
    public void render(GuiGraphics g, int mouseX, int mouseY, float partialTick) {
        Settings s = Settings.INSTANCE;
        long now = System.nanoTime();
        float dt = Math.min(0.1f, (now - lastFrame) / 1e9f);
        lastFrame = now;
        open = Ui.approach(open, closing ? 0f : 1f, dt, closing ? 18f : 9f);
        if (closing && open < 0.04f) {
            super.onClose();
            return;
        }

        g.flush();
        blur.render((float) s.blurRadius * open, partialTick);
        g.fill(0, 0, width, height, Ui.alpha(0x050A18, (float) s.dim * open));

        int cw = columnWidth();
        int rh = row();
        int text = (rh - 8) / 2;

        for (int c = 0; c < columns.size(); c++) {
            Column column = columns.get(c);
            int x = columnX(c);
            // колонки виїжджають по черзі
            float local = Mth.clamp(open * 1.6f - c * 0.15f, 0f, 1f);
            int y = top() + (int) ((1f - local) * (1f - local) * (height * 0.7f));
            int panel = HEADER + column.entries().size() * rh + 5;
            int accent = Hud.accent(c * 3);
            Ui.glass(g, x, y, cw, panel, accent);
            g.drawCenteredString(font, column.title(), x + cw / 2, y + 7, accent);
            y += HEADER;

            // рідка підсвітка: один край тягнеться швидше за інший
            float[] b = blob[c];
            int hovered = mouseX >= x && mouseX < x + cw && mouseY >= y
                    ? (mouseY - y) / rh : -1;
            if (hovered >= 0 && hovered < column.entries().size() && !closing) {
                float target = y + hovered * rh;
                if (b[2] < 0.05f) {
                    b[0] = target;
                    b[1] = target + rh;
                }
                boolean down = target > b[0];
                b[0] = Ui.approach(b[0], target, dt, down ? 12f : 26f);
                b[1] = Ui.approach(b[1], target + rh, dt, down ? 26f : 12f);
                b[2] = Ui.approach(b[2], 1f, dt, 14f);
            } else {
                b[2] = Ui.approach(b[2], 0f, dt, 8f);
            }
            if (b[2] > 0.03f) {
                Ui.round(g, x + 3, (int) b[0], cw - 6, Math.max(4, (int) (b[1] - b[0])), 6, Ui.alpha(accent, 0.22f * b[2]));
            }

            for (int i = 0; i < column.entries().size(); i++) {
                Entry e = column.entries().get(i);
                float[] a = anim.computeIfAbsent(e, k -> new float[2]);
                a[0] = Ui.approach(a[0], i == hovered ? 1f : 0f, dt, 14f);
                int shift = (int) (a[0] * 2);
                if (e.toggle() != null && e.on() == null) {
                    g.drawString(font, e.name(), x + 7 + shift, y + text, accent);
                } else if (e.toggle() != null) {
                    boolean on = e.on().getAsBoolean();
                    a[1] = Ui.approach(a[1], on ? 1f : 0f, dt, 14f);
                    g.drawString(font, e.name(), x + 7 + shift, y + text, on ? 0xFFFFFFFF : 0xFF8294B0);
                    int sx = x + cw - 21;
                    int sy = y + (rh - 8) / 2;
                    float knob = a[1];
                    g.drawManaged(() -> {
                        Ui.round(g, sx, sy, 15, 8, 4, knob > 0.5f ? Ui.alpha(accent, 0.9f) : 0xFF2A3854);
                        Ui.round(g, sx + 1 + (int) (knob * 7), sy + 1, 6, 6, 3, 0xFFFFFFFF);
                    });
                } else {
                    double v = e.value().getAsDouble();
                    float ratio = (float) Mth.clamp((v - e.min()) / (e.max() - e.min()), 0, 1);
                    a[1] = Ui.approach(a[1], ratio, dt, 18f);
                    Ui.round(g, x + 6, y + rh - 3, cw - 12, 2, 1, 0xFF2A3854);
                    Ui.round(g, x + 6, y + rh - 3, (int) ((cw - 12) * a[1]), 2, 1, accent);
                    String value = e.step() >= 1 ? String.valueOf((int) Math.round(v)) : String.format(Locale.ROOT, "%.2f", v);
                    g.drawString(font, e.name(), x + 7 + shift, y + text - 1, 0xFFD0DCF0);
                    g.drawString(font, value, x + cw - 7 - font.width(value), y + text - 1, 0xFFFFFFFF);
                }
                y += rh;
            }
        }
        g.drawCenteredString(font, "Insert / Esc: close  ·  * restart Minecraft to apply shaders", width / 2, height - 11, Ui.alpha(0x8294B0, Math.max(0.05f, open)));
    }

    @Override
    public void onClose() {
        closing = true; // спершу анімація, потім справжнє закриття
    }

    @Override
    public boolean mouseClicked(double mouseX, double mouseY, int button) {
        if (button != 0 || closing) return false;
        int cw = columnWidth();
        for (int c = 0; c < columns.size(); c++) {
            int x = columnX(c);
            int y = top() + HEADER;
            for (Entry e : columns.get(c).entries()) {
                if (mouseX >= x && mouseX < x + cw && mouseY >= y && mouseY < y + row()) {
                    if (e.toggle() != null) {
                        e.toggle().accept(e.on() == null || !e.on().getAsBoolean());
                    } else {
                        dragging = e;
                        dragX = x;
                        drag(mouseX);
                    }
                    return true;
                }
                y += row();
            }
        }
        return false;
    }

    private void drag(double mouseX) {
        double ratio = Mth.clamp((mouseX - dragX - 4) / (columnWidth() - 8), 0, 1);
        double raw = dragging.min() + ratio * (dragging.max() - dragging.min());
        dragging.set().accept(Math.round(raw / dragging.step()) * dragging.step());
    }

    @Override
    public boolean mouseDragged(double mouseX, double mouseY, int button, double dx, double dy) {
        if (dragging == null) return false;
        drag(mouseX);
        return true;
    }

    @Override
    public boolean mouseReleased(double mouseX, double mouseY, int button) {
        dragging = null;
        return true;
    }

    @Override
    public boolean keyPressed(int keyCode, int scanCode, int modifiers) {
        if (FrostClient.menuKey.matches(keyCode, scanCode)) {
            onClose();
            return true;
        }
        return super.keyPressed(keyCode, scanCode, modifiers);
    }

    @Override
    public void removed() {
        Settings.save();
    }

    @Override
    public boolean isPauseScreen() {
        return false;
    }
}
