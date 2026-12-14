package dev.frost.client;

import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.screens.ChatScreen;
import net.minecraftforge.client.event.InputEvent;
import net.minecraftforge.client.event.RenderGuiEvent;
import net.minecraftforge.client.event.RenderGuiOverlayEvent;
import net.minecraftforge.client.event.RenderLivingEvent;
import net.minecraftforge.client.event.RenderNameTagEvent;
import net.minecraftforge.client.gui.overlay.VanillaGuiOverlay;
import net.minecraftforge.client.event.RenderLevelStageEvent;
import net.minecraftforge.client.event.ScreenEvent;
import net.minecraftforge.client.event.ViewportEvent;
import net.minecraftforge.event.TickEvent;
import net.minecraftforge.event.entity.player.AttackEntityEvent;
import net.minecraftforge.event.entity.player.PlayerInteractEvent;
import net.minecraftforge.eventbus.api.Event;
import net.minecraftforge.eventbus.api.SubscribeEvent;

public class ClientEvents {
    @SubscribeEvent
    public void onTick(TickEvent.ClientTickEvent event) {
        if (event.phase != TickEvent.Phase.END) return;
        Minecraft mc = Minecraft.getInstance();
        Settings s = Settings.INSTANCE;

        while (FrostClient.menuKey.consumeClick()) {
            if (mc.screen == null) mc.setScreen(new MenuScreen());
        }
        while (FrostClient.auraKey.consumeClick()) {
            s.killAura = !s.killAura;
            Settings.save();
        }

        if (mc.player == null || mc.level == null || mc.gameMode == null) {
            Combat.reset();
            Visuals.reset();
            Finder.reset();
            return;
        }
        if (mc.isPaused()) return;

        FpsBoost.tick(mc, s);
        Extras.tick(mc, s);
        Finder.tick(mc, s);
        ChestMemory.tick(mc, s);
        Combat.autoTotem(mc, s);
        Combat.killAura(mc, s);
        Visuals.tick(mc, s);
        SkinOverride.tick(mc);
    }

    @SubscribeEvent
    public void onUseBlock(PlayerInteractEvent.RightClickBlock event) {
        if (event.getLevel().isClientSide()) ChestMemory.clicked(event.getPos(), event.getFace(), event.getItemStack());
    }

    @SubscribeEvent
    public void onHud(RenderGuiEvent.Post event) {
        Hud.render(event.getGuiGraphics());
    }

    @SubscribeEvent
    public void onWorldOverlay(RenderLevelStageEvent event) {
        if (event.getStage() == RenderLevelStageEvent.Stage.AFTER_TRANSLUCENT_BLOCKS) {
            Finder.render(event.getPoseStack(), event.getCamera().getPosition());
        }
    }

    @SubscribeEvent
    public void onRenderLiving(RenderLivingEvent.Pre<?, ?> event) {
        if (FpsBoost.hide(event.getEntity())) event.setCanceled(true);
    }

    @SubscribeEvent
    public void onCrosshair(RenderGuiOverlayEvent.Pre event) {
        Settings s = Settings.INSTANCE;
        if (s.fpsBoost && s.fpsUltra && event.getOverlay().id().equals(VanillaGuiOverlay.VIGNETTE.id())) {
            event.setCanceled(true);
        }
        if (s.crosshair && event.getOverlay().id().equals(VanillaGuiOverlay.CROSSHAIR.id())) {
            event.setCanceled(true);
        }
    }

    @SubscribeEvent
    public void onClick(InputEvent.MouseButton.Pre event) {
        if (event.getAction() == 1 && Minecraft.getInstance().screen == null) Extras.click(event.getButton());
    }

    @SubscribeEvent
    public void onNameTag(RenderNameTagEvent event) {
        if (Settings.INSTANCE.fpsBoost && Settings.INSTANCE.fpsUltra) event.setResult(Event.Result.DENY);
    }

    // перетягування HUD, поки відкритий чат
    @SubscribeEvent
    public void onHudPress(ScreenEvent.MouseButtonPressed.Pre event) {
        if (event.getScreen() instanceof ChatScreen
                && Layout.press(event.getMouseX(), event.getMouseY(), event.getButton())) {
            event.setCanceled(true);
        }
    }

    @SubscribeEvent
    public void onHudDrag(ScreenEvent.MouseDragged.Pre event) {
        if (event.getScreen() instanceof ChatScreen && Layout.drag(event.getMouseX(), event.getMouseY())) {
            event.setCanceled(true);
        }
    }

    @SubscribeEvent
    public void onHudRelease(ScreenEvent.MouseButtonReleased.Pre event) {
        if (Layout.release()) event.setCanceled(true);
    }

    @SubscribeEvent
    public void onAttack(AttackEntityEvent event) {
        if (event.getEntity().level().isClientSide && Settings.INSTANCE.hitEffects) {
            Visuals.hit(Minecraft.getInstance(), event.getTarget());
        }
    }

    @SubscribeEvent
    public void onFogColor(ViewportEvent.ComputeFogColor event) {
        if (Settings.INSTANCE.blackSky) {
            event.setRed(0f);
            event.setGreen(0f);
            event.setBlue(0f);
        }
    }

    @SubscribeEvent
    public void onSky(RenderLevelStageEvent event) {
        if (event.getStage() == RenderLevelStageEvent.Stage.AFTER_SKY) {
            Visuals.blackSky(Minecraft.getInstance(), Settings.INSTANCE);
        }
    }

    @SubscribeEvent
    public void onFov(ViewportEvent.ComputeFov event) {
        Minecraft mc = Minecraft.getInstance();
        if (Settings.INSTANCE.zoom && mc.screen == null && FrostClient.zoomKey.isDown()) {
            event.setFOV(event.getFOV() * 0.3);
        }
    }
}
