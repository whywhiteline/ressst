package dev.frost.client;

import com.mojang.blaze3d.systems.RenderSystem;
import net.minecraft.client.CloudStatus;
import net.minecraft.client.Minecraft;
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.core.particles.ParticleTypes;
import net.minecraft.util.RandomSource;
import net.minecraft.world.effect.MobEffectInstance;
import net.minecraft.world.effect.MobEffects;
import net.minecraft.world.entity.Entity;
import org.lwjgl.opengl.GL11;

public final class Visuals {
    private static boolean gaveNightVision;

    public static void reset() {
        gaveNightVision = false;
    }

    public static void tick(Minecraft mc, Settings s) {
        LocalPlayer p = mc.player;
        RandomSource random = p.getRandom();

        if (s.snow && !s.fpsBoost) {
            for (int i = 0; i < (int) s.snowAmount; i++) {
                double x = p.getX() + (random.nextDouble() - 0.5) * 24;
                double y = p.getY() + 2 + random.nextDouble() * 8;
                double z = p.getZ() + (random.nextDouble() - 0.5) * 24;
                mc.level.addParticle(ParticleTypes.SNOWFLAKE, x, y, z,
                        (random.nextDouble() - 0.5) * 0.02, -0.08, (random.nextDouble() - 0.5) * 0.02);
            }
        }
        if (s.trail && !s.fpsBoost && p.getDeltaMovement().horizontalDistanceSqr() > 0.005) {
            mc.level.addParticle(ParticleTypes.END_ROD,
                    p.getX() + (random.nextDouble() - 0.5) * 0.4, p.getY() + 0.15,
                    p.getZ() + (random.nextDouble() - 0.5) * 0.4, 0, 0.01, 0);
        }
        if (s.noRain || s.fpsBoost) {
            mc.level.setRainLevel(0f);
            mc.level.setThunderLevel(0f);
        }
        if (s.forceNight) {
            mc.level.setDayTime(18000L);
        }
        // нічне бачення тільки на клієнті; чужий (серверний) ефект не чіпаємо
        if (s.fullbright) {
            MobEffectInstance current = p.getEffect(MobEffects.NIGHT_VISION);
            if (current == null || (gaveNightVision && current.getDuration() < 300)) {
                p.addEffect(new MobEffectInstance(MobEffects.NIGHT_VISION, 600, 0, false, false, false));
                gaveNightVision = true;
            }
        } else if (gaveNightVision) {
            p.removeEffect(MobEffects.NIGHT_VISION);
            gaveNightVision = false;
        }
        if (s.autoSprint && p.input.forwardImpulse > 0 && !p.horizontalCollision && !p.isShiftKeyDown()
                && !p.isUsingItem() && p.getFoodData().getFoodLevel() > 6) {
            p.setSprinting(true);
        }
        clouds(mc, s);
    }

    /** Ховає хмари (чорне небо або FPS буст) і повертає як було. */
    private static void clouds(Minecraft mc, Settings s) {
        boolean off = s.blackSky || s.fpsBoost;
        if (off && s.savedClouds == null) {
            s.savedClouds = mc.options.cloudStatus().get().name();
            mc.options.cloudStatus().set(CloudStatus.OFF);
            Settings.save();
        } else if (!off && s.savedClouds != null) {
            mc.options.cloudStatus().set(CloudStatus.valueOf(s.savedClouds));
            s.savedClouds = null;
            Settings.save();
        }
    }

    /** Викликається одразу після неба: заливає кадр чорним, світ малюється поверх. */
    public static void blackSky(Minecraft mc, Settings s) {
        if (!s.blackSky) return;
        RenderSystem.clearColor(0f, 0f, 0f, 1f);
        RenderSystem.clear(GL11.GL_COLOR_BUFFER_BIT, Minecraft.ON_OSX);
    }

    public static void hit(Minecraft mc, Entity target) {
        if (mc.level == null) return;
        RandomSource random = mc.level.getRandom();
        for (int i = 0; i < 14; i++) {
            mc.level.addParticle(i % 2 == 0 ? ParticleTypes.END_ROD : ParticleTypes.ENCHANTED_HIT,
                    target.getX(), target.getY() + target.getBbHeight() * 0.6, target.getZ(),
                    (random.nextDouble() - 0.5) * 0.35, random.nextDouble() * 0.25, (random.nextDouble() - 0.5) * 0.35);
        }
    }
}
