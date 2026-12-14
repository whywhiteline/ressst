package dev.frost.client;

import net.minecraft.client.GraphicsStatus;
import net.minecraft.client.Minecraft;
import net.minecraft.client.Options;
import net.minecraft.client.ParticleStatus;
import net.minecraft.world.entity.LivingEntity;

import java.util.HashMap;
import java.util.Map;

/** Ставить мінімальну графіку, а при вимкненні повертає як було. */
public final class FpsBoost {
    public static void tick(Minecraft mc, Settings s) {
        // ультра: прибираємо всі частинки, поки вони не накопичились
        if (s.fpsBoost && s.fpsUltra && mc.level != null && mc.level.getGameTime() % 5 == 0) {
            mc.particleEngine.setLevel(mc.level);
        }
        Options o = mc.options;
        if (s.fpsBoost && s.savedVideo == null) {
            Map<String, String> old = new HashMap<>();
            old.put("render", String.valueOf(o.renderDistance().get()));
            old.put("simulation", String.valueOf(o.simulationDistance().get()));
            old.put("entities", String.valueOf(o.entityDistanceScaling().get()));
            old.put("particles", o.particles().get().name());
            old.put("graphics", o.graphicsMode().get().name());
            old.put("ao", String.valueOf(o.ambientOcclusion().get()));
            old.put("shadows", String.valueOf(o.entityShadows().get()));
            old.put("blend", String.valueOf(o.biomeBlendRadius().get()));
            old.put("vsync", String.valueOf(o.enableVsync().get()));
            old.put("limit", String.valueOf(o.framerateLimit().get()));
            s.savedVideo = old;
            Settings.save();

            o.renderDistance().set((int) s.boostDistance);
            o.simulationDistance().set(5);
            o.entityDistanceScaling().set(0.5); // мінімум гри
            o.particles().set(ParticleStatus.MINIMAL);
            o.graphicsMode().set(GraphicsStatus.FAST);
            o.ambientOcclusion().set(false);
            o.entityShadows().set(false);
            o.biomeBlendRadius().set(0);
            o.enableVsync().set(false);
            o.framerateLimit().set(260);
            mc.levelRenderer.allChanged();
        } else if (s.fpsBoost && mc.screen == null && o.renderDistance().get() != (int) s.boostDistance) {
            o.renderDistance().set((int) s.boostDistance); // повзунок змінили під час буста
        } else if (!s.fpsBoost && s.savedVideo != null) {
            Map<String, String> old = s.savedVideo;
            o.renderDistance().set(Integer.parseInt(old.get("render")));
            o.simulationDistance().set(Integer.parseInt(old.get("simulation")));
            o.entityDistanceScaling().set(Double.parseDouble(old.get("entities")));
            o.particles().set(ParticleStatus.valueOf(old.get("particles")));
            o.graphicsMode().set(GraphicsStatus.valueOf(old.get("graphics")));
            o.ambientOcclusion().set(Boolean.parseBoolean(old.get("ao")));
            o.entityShadows().set(Boolean.parseBoolean(old.get("shadows")));
            o.biomeBlendRadius().set(Integer.parseInt(old.get("blend")));
            o.enableVsync().set(Boolean.parseBoolean(old.get("vsync")));
            o.framerateLimit().set(Integer.parseInt(old.get("limit")));
            s.savedVideo = null;
            Settings.save();
            mc.levelRenderer.allChanged();
        }
    }

    /** Чи не малювати цю істоту, бо вона далеко. Гравців малюємо завжди. */
    public static boolean hide(LivingEntity e) {
        Settings s = Settings.INSTANCE;
        Minecraft mc = Minecraft.getInstance();
        return s.fpsBoost && mc.player != null && !(e instanceof net.minecraft.world.entity.player.Player)
                && e.distanceToSqr(mc.player) > s.cullDistance * s.cullDistance;
    }
}
