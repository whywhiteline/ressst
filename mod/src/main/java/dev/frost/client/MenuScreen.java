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

    public MenuScreen() {
        super(Component.literal("Frost Client"));
        Settings s = Settings.INSTANCE;
        columns.add(new Column("Бій", List.of(
                toggle("KillAura [R]", () -> s.killAura, v -> s.killAura = v),
                slider("Дальність", () -> s.auraRange, v -> s.auraRange = v, 2, 4.5, 0.1),
                toggle("Гравці", () -> s.auraPlayers, v -> s.auraPlayers = v),
                toggle("Монстри", () -> s.auraMobs, v -> s.auraMobs = v),
                toggle("Тварини", () -> s.auraAnimals, v -> s.auraAnimals = v),
                slider("Кут огляду", () -> s.auraFov, v -> s.auraFov = v, 30, 360, 10),
                toggle("Кілька цілей", () -> s.auraMulti, v -> s.auraMulti = v),
                toggle("Повертати камеру", () -> s.auraRotate, v -> s.auraRotate = v),
                action("Пресет: Легіт", () -> Combat.preset(s, false)),
                action("Пресет: Рейдж", () -> Combat.preset(s, true)),
                toggle("Авто-тотем", () -> s.autoTotem, v -> s.autoTotem = v),
                slider("Тотем при HP", () -> s.totemHealth, v -> s.totemHealth = v, 2, 20, 1))));
        columns.add(new Column("Візуал", List.of(
                toggle("Сніг", () -> s.snow, v -> s.snow = v),
                slider("Кількість", () -> s.snowAmount, v -> s.snowAmount = v, 1, 60, 1),
                toggle("Чорне небо", () -> s.blackSky, v -> s.blackSky = v),
                toggle("Без дощу", () -> s.noRain, v -> s.noRain = v),
                toggle("Вічна ніч", () -> s.forceNight, v -> s.forceNight = v),
                toggle("Fullbright", () -> s.fullbright, v -> s.fullbright = v),
                toggle("Слід", () -> s.trail, v -> s.trail = v),
                toggle("Ефекти удару", () -> s.hitEffects, v -> s.hitEffects = v),
                toggle("Віньєтка", () -> s.vignette, v -> s.vignette = v))));
        columns.add(new Column("Пошук", List.of(
                toggle("X-Ray", () -> s.xray, v -> s.xray = v),
                action("Вибрати блоки…", () -> minecraft.setScreen(new BlockScreen(this))),
                slider("Радіус", () -> s.xrayRadius, v -> s.xrayRadius = v, 16, 96, 8),
                toggle("ESP гравців", () -> s.playerEsp, v -> s.playerEsp = v),
                toggle("ESP скринь", () -> s.chestEsp, v -> s.chestEsp = v),
                toggle("Вміст скринь", () -> s.chestContents, v -> s.chestContents = v),
                toggle("Лінії до цілей", () -> s.tracers, v -> s.tracers = v),
                toggle("Список поруч", () -> s.radar, v -> s.radar = v),
                toggle("Точка смерті", () -> s.deathPoint, v -> s.deathPoint = v))));
        columns.add(new Column("Інше", List.of(
                toggle("FPS буст", () -> s.fpsBoost, v -> s.fpsBoost = v),
                slider("Моби далі ніж", () -> s.cullDistance, v -> s.cullDistance = v, 16, 96, 8),
                toggle("Клавіші + CPS", () -> s.keystrokes, v -> s.keystrokes = v),
                toggle("Свій приціл", () -> s.crosshair, v -> s.crosshair = v),
                toggle("Авто-інструмент", () -> s.autoTool, v -> s.autoTool = v),
                toggle("HUD", () -> s.hud, v -> s.hud = v),
                toggle("HUD цілі", () -> s.targetHud, v -> s.targetHud = v),
                toggle("Веселка", () -> s.rainbow, v -> s.rainbow = v),
                toggle("Авто-спринт", () -> s.autoSprint, v -> s.autoSprint = v),
                toggle("Зум [C]", () -> s.zoom, v -> s.zoom = v),
                slider("Блюр", () -> s.blurRadius, v -> s.blurRadius = v, 0, 24, 1),
                slider("Затемнення", () -> s.dim, v -> s.dim = v, 0, 0.8, 0.05))));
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

    private int top() {
        int rows = columns.stream().mapToInt(col -> col.entries().size()).max().orElse(0);
        return Math.max(2, (height - HEADER - rows * ROW - 14) / 2);
    }

    @Override
    public void render(GuiGraphics g, int mouseX, int mouseY, float partialTick) {
        Settings s = Settings.INSTANCE;
        g.flush();
        blur.render((float) s.blurRadius, partialTick);
        g.fill(0, 0, width, height, (int) (s.dim * 255) << 24 | 0x050A18);

        open += (1f - open) * 0.25f; // плавна поява
        int cw = columnWidth();
        int slide = (int) ((1f - open) * 30);

        for (int c = 0; c < columns.size(); c++) {
            Column column = columns.get(c);
            int x = columnX(c);
            int y = top() + slide * (c + 1);
            int height = HEADER + column.entries().size() * ROW + 3;
            g.fill(x, y, x + cw, y + height, 0xD00B1426);
            g.fill(x, y, x + cw, y + 2, Hud.accent(c * 3));
            g.drawCenteredString(font, column.title(), x + cw / 2, y + 7, Hud.accent(c * 3));
            y += HEADER;
            for (Entry e : column.entries()) {
                boolean hover = mouseX >= x && mouseX < x + cw && mouseY >= y && mouseY < y + ROW;
                if (hover) g.fill(x + 2, y, x + cw - 2, y + ROW, 0x30FFFFFF);
                if (e.toggle() != null && e.on() == null) {
                    g.drawString(font, e.name(), x + 6, y + 4, Hud.accent(c * 3));
                } else if (e.toggle() != null) {
                    boolean on = e.on().getAsBoolean();
                    g.drawString(font, e.name(), x + 6, y + 4, on ? 0xFFFFFFFF : 0xFF8294B0);
                    g.fill(x + cw - 12, y + 5, x + cw - 6, y + 11, on ? Hud.accent(c * 3) : 0xFF2A3854);
                } else {
                    double v = e.value().getAsDouble();
                    double ratio = Mth.clamp((v - e.min()) / (e.max() - e.min()), 0, 1);
                    g.fill(x + 4, y + 1, x + 4 + (int) ((cw - 8) * ratio), y + ROW - 1, 0x66307AC8);
                    String text = e.step() >= 1 ? String.valueOf((int) Math.round(v)) : String.format(Locale.ROOT, "%.2f", v);
                    g.drawString(font, e.name(), x + 6, y + 4, 0xFFD0DCF0);
                    g.drawString(font, text, x + cw - 6 - font.width(text), y + 4, 0xFFFFFFFF);
                }
                y += ROW;
            }
        }
        g.drawCenteredString(font, "Insert / Esc: закрити", width / 2, height - 12, 0xFF8294B0);
    }

    @Override
    public boolean mouseClicked(double mouseX, double mouseY, int button) {
        if (button != 0) return false;
        int cw = columnWidth();
        for (int c = 0; c < columns.size(); c++) {
            int x = columnX(c);
            int y = top() + HEADER;
            for (Entry e : columns.get(c).entries()) {
                if (mouseX >= x && mouseX < x + cw && mouseY >= y && mouseY < y + ROW) {
                    if (e.toggle() != null) {
                        e.toggle().accept(e.on() == null || !e.on().getAsBoolean());
                    } else {
                        dragging = e;
                        dragX = x;
                        drag(mouseX);
                    }
                    return true;
                }
                y += ROW;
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
