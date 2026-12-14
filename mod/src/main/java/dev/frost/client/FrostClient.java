package dev.frost.client;

import com.mojang.blaze3d.platform.InputConstants;
import com.mojang.logging.LogUtils;
import net.minecraft.client.KeyMapping;
import net.minecraftforge.api.distmarker.Dist;
import net.minecraftforge.client.event.RegisterKeyMappingsEvent;
import net.minecraftforge.common.MinecraftForge;
import net.minecraftforge.fml.common.Mod;
import net.minecraftforge.fml.javafmlmod.FMLJavaModLoadingContext;
import net.minecraftforge.fml.loading.FMLEnvironment;
import org.lwjgl.glfw.GLFW;
import org.slf4j.Logger;

@Mod(FrostClient.ID)
public class FrostClient {
    public static final String ID = "frostclient";
    public static final Logger LOGGER = LogUtils.getLogger();

    public static KeyMapping menuKey;
    public static KeyMapping auraKey;
    public static KeyMapping zoomKey;

    public FrostClient() {
        if (FMLEnvironment.dist != Dist.CLIENT) return;
        FMLJavaModLoadingContext.get().getModEventBus().addListener(this::registerKeys);
        MinecraftForge.EVENT_BUS.register(new ClientEvents());
    }

    private void registerKeys(RegisterKeyMappingsEvent event) {
        menuKey = key("menu", GLFW.GLFW_KEY_INSERT);
        auraKey = key("killaura", GLFW.GLFW_KEY_R);
        zoomKey = key("zoom", GLFW.GLFW_KEY_C);
        event.register(menuKey);
        event.register(auraKey);
        event.register(zoomKey);
    }

    private static KeyMapping key(String name, int code) {
        return new KeyMapping("key.frostclient." + name, InputConstants.Type.KEYSYM, code, "key.categories.frostclient");
    }
}
