package dev.frost.client;

import com.mojang.blaze3d.platform.Lighting;
import com.mojang.blaze3d.vertex.PoseStack;
import com.mojang.math.Axis;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.client.gui.components.Button;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.renderer.LevelRenderer;
import net.minecraft.client.renderer.LightTexture;
import net.minecraft.client.renderer.RenderType;
import net.minecraft.client.renderer.block.BlockRenderDispatcher;
import net.minecraft.client.renderer.texture.OverlayTexture;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Direction;
import net.minecraft.network.chat.Component;
import net.minecraft.util.Mth;
import net.minecraft.world.level.block.RenderShape;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraftforge.client.model.data.ModelData;
import org.joml.Matrix4f;

import java.util.ArrayList;
import java.util.List;

/** 3D-модель того, що навколо скрині. Крутиться мишкою, колесо наближає. */
public class ChestViewScreen extends Screen {
    private record Piece(int x, int y, int z, BlockState state) {}

    private final Screen parent;
    private final List<Piece> pieces = new ArrayList<>();
    private BlockPos target;
    private int radius = 6;
    private int ceiling = 2; // скільки шарів над скринею показувати
    private float yaw = 45;
    private float pitch = 30;
    private float zoom = 1;

    public ChestViewScreen(Screen parent) {
        super(Component.literal("3D скриня"));
        this.parent = parent;
    }

    @Override
    protected void init() {
        if (target == null) {
            Finder.rescan(minecraft);
            target = Finder.lookedChest(minecraft);
            if (target == null && !Finder.chests().isEmpty()) target = Finder.chests().get(0);
        }
        int y = height - 26;
        int x = width / 2 - 162;
        button(x, y, "Радіус −", () -> radius = Math.max(3, radius - 1));
        button(x + 82, y, "Радіус +", () -> radius = Math.min(10, radius + 1));
        button(x + 164, y, "Зріз нижче", () -> ceiling = Math.max(0, ceiling - 1));
        button(x + 246, y, "Зріз вище", () -> ceiling = Math.min(8, ceiling + 1));
        rebuild();
    }

    private void button(int x, int y, String label, Runnable run) {
        addRenderableWidget(Button.builder(Component.literal(label), b -> {
            run.run();
            rebuild();
        }).bounds(x, y, 78, 18).build());
    }

    /** Збирає видимі блоки; повністю закриті з усіх боків пропускає. */
    private void rebuild() {
        pieces.clear();
        if (target == null || minecraft.level == null) return;
        for (int y = -2; y <= ceiling; y++) {
            for (int x = -radius; x <= radius; x++) {
                for (int z = -radius; z <= radius; z++) {
                    BlockPos pos = target.offset(x, y, z);
                    BlockState state = minecraft.level.getBlockState(pos);
                    if (state.isAir() || state.getRenderShape() == RenderShape.INVISIBLE) continue;
                    if (!buried(pos, x, y, z)) pieces.add(new Piece(x, y, z, state));
                }
            }
        }
    }

    private boolean buried(BlockPos pos, int x, int y, int z) {
        for (Direction d : Direction.values()) {
            int nx = x + d.getStepX();
            int ny = y + d.getStepY();
            int nz = z + d.getStepZ();
            if (Math.abs(nx) > radius || Math.abs(nz) > radius || ny < -2 || ny > ceiling) return false;
            BlockPos next = pos.relative(d);
            if (!minecraft.level.getBlockState(next).isSolidRender(minecraft.level, next)) return false;
        }
        return true;
    }

    @Override
    public void render(GuiGraphics g, int mouseX, int mouseY, float partialTick) {
        g.fill(0, 0, width, height, 0xE0060C1C);
        if (target == null) {
            g.drawCenteredString(font, "Поблизу немає жодної скрині", width / 2, height / 2, 0xFFFFFFFF);
        } else {
            g.drawCenteredString(font, ChestMemory.describe(target) + " · " + ChestMemory.label(target),
                    width / 2, 8, Hud.accent(0));
            g.drawCenteredString(font, "радіус " + radius + " · крути мишкою · колесо наближає", width / 2, 20, 0xFF8294B0);
            model(g);
        }
        super.render(g, mouseX, mouseY, partialTick);
    }

    private void model(GuiGraphics g) {
        g.flush();
        float scale = Math.min(width, height) / (radius * 3.0f) * zoom;
        PoseStack pose = g.pose();
        pose.pushPose();
        pose.translate(width / 2f, height / 2f, 500);
        pose.mulPoseMatrix(new Matrix4f().scaling(scale, scale, -scale));
        pose.mulPose(Axis.ZP.rotationDegrees(180));
        pose.mulPose(Axis.XP.rotationDegrees(-pitch));
        pose.mulPose(Axis.YP.rotationDegrees(yaw));

        Lighting.setupFor3DItems();
        BlockRenderDispatcher blocks = minecraft.getBlockRenderer();
        for (Piece p : pieces) {
            pose.pushPose();
            pose.translate(p.x() - 0.5, p.y() - 0.5, p.z() - 0.5);
            blocks.renderSingleBlock(p.state(), pose, g.bufferSource(), LightTexture.FULL_BRIGHT,
                    OverlayTexture.NO_OVERLAY, ModelData.EMPTY, null);
            pose.popPose();
        }
        // рамка навколо скрині та мітка, де стоїш ти
        LevelRenderer.renderLineBox(pose, g.bufferSource().getBuffer(RenderType.lines()),
                -0.55, -0.55, -0.55, 0.55, 0.55, 0.55, 1f, 0.8f, 0.2f, 1f);
        BlockPos me = minecraft.player.blockPosition().subtract(target);
        if (Math.abs(me.getX()) <= radius && Math.abs(me.getZ()) <= radius && Math.abs(me.getY()) <= 8) {
            LevelRenderer.renderLineBox(pose, g.bufferSource().getBuffer(RenderType.lines()),
                    me.getX() - 0.3, me.getY() - 0.5, me.getZ() - 0.3,
                    me.getX() + 0.3, me.getY() + 1.3, me.getZ() + 0.3, 0.3f, 0.7f, 1f, 1f);
        }
        g.flush();
        Lighting.setupFor3DItems();
        pose.popPose();
    }

    @Override
    public boolean mouseDragged(double mouseX, double mouseY, int button, double dx, double dy) {
        yaw += (float) dx;
        pitch = Mth.clamp(pitch + (float) dy, -10, 90);
        return true;
    }

    @Override
    public boolean mouseScrolled(double mouseX, double mouseY, double delta) {
        zoom = Mth.clamp(zoom + (float) delta * 0.1f, 0.5f, 2.5f);
        return true;
    }

    @Override
    public void onClose() {
        minecraft.setScreen(parent);
    }

    @Override
    public boolean isPauseScreen() {
        return false;
    }
}
