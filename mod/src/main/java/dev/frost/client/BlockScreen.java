package dev.frost.client;

import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.client.gui.components.EditBox;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.network.chat.Component;
import net.minecraft.util.Mth;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.Items;
import net.minecraft.world.level.block.Block;

import java.util.ArrayList;
import java.util.List;
import java.util.Locale;

/** Вибір блоків для X-Ray: будь-який блок гри чи модів, з пошуком. */
public class BlockScreen extends Screen {
    private static final int CELL = 20;
    private final Screen parent;
    private final List<Block> shown = new ArrayList<>();
    private String query = "";
    private int scroll;

    public BlockScreen(Screen parent) {
        super(Component.literal("X-Ray Blocks"));
        this.parent = parent;
    }

    @Override
    protected void init() {
        EditBox search = new EditBox(font, width / 2 - 100, 20, 200, 18, Component.literal("Search blocks"));
        search.setValue(query);
        search.setResponder(this::filter);
        addRenderableWidget(search);
        setInitialFocus(search);
        filter(query);
    }

    private void filter(String text) {
        query = text;
        String q = text.toLowerCase(Locale.ROOT);
        shown.clear();
        for (Block block : BuiltInRegistries.BLOCK) {
            if (block.asItem() == Items.AIR) continue; // без іконки: вода, повітря тощо
            if (BuiltInRegistries.BLOCK.getKey(block).toString().contains(q)
                    || block.getName().getString().toLowerCase(Locale.ROOT).contains(q)) {
                shown.add(block);
            }
        }
        scroll = 0;
    }

    private int columns() {
        return Math.max(1, (width - 40) / CELL);
    }

    private int rows() {
        return Math.max(1, (height - 70) / CELL);
    }

    private Block at(double mouseX, double mouseY) {
        int left = (width - columns() * CELL) / 2;
        int col = (int) Math.floor((mouseX - left) / CELL);
        int row = (int) Math.floor((mouseY - 46) / CELL);
        if (col < 0 || col >= columns() || row < 0 || row >= rows()) return null;
        int index = (row + scroll) * columns() + col;
        return index < shown.size() ? shown.get(index) : null;
    }

    @Override
    public void render(GuiGraphics g, int mouseX, int mouseY, float partialTick) {
        g.fill(0, 0, width, height, 0xD0060C1C);
        g.drawCenteredString(font, "Selected: " + Settings.INSTANCE.xrayBlocks.size()
                + "   (click to toggle, scroll to browse)", width / 2, 7, Hud.accent(0));
        int left = (width - columns() * CELL) / 2;
        for (int i = 0; i < rows() * columns(); i++) {
            int index = scroll * columns() + i;
            if (index >= shown.size()) break;
            int x = left + i % columns() * CELL;
            int y = 46 + i / columns() * CELL;
            boolean on = Settings.INSTANCE.xrayBlocks.contains(BuiltInRegistries.BLOCK.getKey(shown.get(index)).toString());
            g.fill(x + 1, y + 1, x + CELL - 1, y + CELL - 1, on ? 0xC02E86D8 : 0x50FFFFFF);
            g.renderItem(new ItemStack(shown.get(index)), x + 2, y + 2);
        }
        g.drawCenteredString(font, "Esc: back", width / 2, height - 12, 0xFF8294B0);
        super.render(g, mouseX, mouseY, partialTick);
        Block hovered = at(mouseX, mouseY);
        if (hovered != null) g.renderTooltip(font, hovered.getName(), mouseX, mouseY);
    }

    @Override
    public boolean mouseClicked(double mouseX, double mouseY, int button) {
        Block block = at(mouseX, mouseY);
        if (block != null && button == 0) {
            String id = BuiltInRegistries.BLOCK.getKey(block).toString();
            List<String> list = Settings.INSTANCE.xrayBlocks;
            if (!list.remove(id)) list.add(id);
            return true;
        }
        return super.mouseClicked(mouseX, mouseY, button);
    }

    @Override
    public boolean mouseScrolled(double mouseX, double mouseY, double delta) {
        int max = Math.max(0, (shown.size() + columns() - 1) / columns() - rows());
        scroll = Mth.clamp(scroll - (int) Math.signum(delta), 0, max);
        return true;
    }

    @Override
    public void onClose() {
        Settings.save();
        minecraft.setScreen(parent);
    }

    @Override
    public boolean isPauseScreen() {
        return false;
    }
}
