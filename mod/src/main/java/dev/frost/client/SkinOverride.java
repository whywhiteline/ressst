package dev.frost.client;

import com.mojang.authlib.minecraft.MinecraftProfileTexture;
import com.mojang.blaze3d.platform.NativeImage;
import net.minecraft.client.Minecraft;
import net.minecraft.client.multiplayer.PlayerInfo;
import net.minecraft.client.renderer.texture.DynamicTexture;
import net.minecraft.resources.ResourceLocation;
import net.minecraftforge.fml.loading.FMLPaths;

import java.io.IOException;
import java.io.InputStream;
import java.lang.reflect.Field;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Map;

/** Показує скін із frostclient/skin.png. Бачиш його тільки ти. */
public final class SkinOverride {
    private static ResourceLocation texture;
    private static boolean slim;
    private static long loadedAt = -1;
    private static int timer;
    private static boolean failed;

    public static void tick(Minecraft mc) {
        if (failed || mc.getConnection() == null) return;
        if (timer-- <= 0) {
            timer = 40;
            reload(mc);
        }
        if (texture == null) return;
        PlayerInfo info = mc.getConnection().getPlayerInfo(mc.player.getUUID());
        if (info == null) return;
        info.getSkinLocation(); // запускає завантаження офіційного скіна, щоб потім його перекрити
        try {
            apply(info);
        } catch (ReflectiveOperationException | RuntimeException e) {
            FrostClient.LOGGER.warn("Не вдалося замінити скін", e);
            failed = true;
        }
    }

    private static void reload(Minecraft mc) {
        Path dir = FMLPaths.GAMEDIR.get().resolve("frostclient");
        Path png = dir.resolve("skin.png");
        try {
            if (!Files.exists(png)) return;
            long modified = Files.getLastModifiedTime(png).toMillis();
            Path meta = dir.resolve("skin.json");
            slim = Files.exists(meta) && Files.readString(meta).contains("true");
            if (modified == loadedAt) return;
            loadedAt = modified;
            try (InputStream in = Files.newInputStream(png)) {
                NativeImage image = NativeImage.read(in);
                if (image.getWidth() != 64 || image.getHeight() != 64) {
                    image.close();
                    return;
                }
                // register звільняє попередню текстуру з тим самим іменем
                ResourceLocation id = new ResourceLocation(FrostClient.ID, "skin");
                mc.getTextureManager().register(id, new DynamicTexture(image));
                texture = id;
            }
        } catch (IOException e) {
            FrostClient.LOGGER.warn("Не вдалося прочитати skin.png", e);
        }
    }

    /** Поля PlayerInfo шукаємо за типом: там одна Map (текстури) і один String (модель). */
    @SuppressWarnings("unchecked")
    private static void apply(PlayerInfo info) throws ReflectiveOperationException {
        for (Field f : PlayerInfo.class.getDeclaredFields()) {
            if (java.lang.reflect.Modifier.isStatic(f.getModifiers())) continue;
            if (Map.class.isAssignableFrom(f.getType())) {
                f.setAccessible(true);
                ((Map<MinecraftProfileTexture.Type, ResourceLocation>) f.get(info))
                        .put(MinecraftProfileTexture.Type.SKIN, texture);
            } else if (f.getType() == String.class) {
                f.setAccessible(true);
                f.set(info, slim ? "slim" : "default");
            }
        }
    }
}
