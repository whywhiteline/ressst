package dev.frost.client;

import com.google.gson.JsonSyntaxException;
import com.mojang.blaze3d.systems.RenderSystem;
import net.minecraft.client.Minecraft;
import net.minecraft.client.renderer.PostChain;
import net.minecraft.client.renderer.PostPass;
import net.minecraft.resources.ResourceLocation;

import java.io.IOException;
import java.lang.reflect.Field;
import java.util.List;

/** Блюр фону меню з регульованим радіусом. */
public final class Blur {
    private PostChain chain;
    private List<?> passes;
    private int width;
    private int height;
    private boolean failed;

    public void render(float radius, float partialTick) {
        if (failed || radius < 1f) return;
        Minecraft mc = Minecraft.getInstance();
        try {
            if (chain == null) {
                chain = new PostChain(mc.getTextureManager(), mc.getResourceManager(), mc.getMainRenderTarget(),
                        new ResourceLocation(FrostClient.ID, "shaders/post/menu_blur.json"));
                passes = findPasses(chain);
            }
            if (width != mc.getWindow().getWidth() || height != mc.getWindow().getHeight()) {
                width = mc.getWindow().getWidth();
                height = mc.getWindow().getHeight();
                chain.resize(width, height);
            }
            for (Object pass : passes) {
                ((PostPass) pass).getEffect().safeGetUniform("Radius").set(radius);
            }
            RenderSystem.disableBlend();
            RenderSystem.disableDepthTest();
            chain.process(partialTick);
        } catch (IOException | JsonSyntaxException | ReflectiveOperationException e) {
            FrostClient.LOGGER.warn("Background blur is unavailable", e);
            failed = true;
        } finally {
            mc.getMainRenderTarget().bindWrite(false);
            RenderSystem.enableDepthTest();
        }
    }

    /** Поле шукаємо за типом, щоб не залежати від обфускованої назви. */
    private static List<?> findPasses(PostChain chain) throws ReflectiveOperationException {
        for (Field f : PostChain.class.getDeclaredFields()) {
            if (!List.class.isAssignableFrom(f.getType())) continue;
            f.setAccessible(true);
            List<?> list = (List<?>) f.get(chain);
            if (!list.isEmpty() && list.get(0) instanceof PostPass) return list;
        }
        throw new NoSuchFieldException("passes");
    }

    public void close() {
        if (chain != null) {
            chain.close();
            chain = null;
        }
    }
}
