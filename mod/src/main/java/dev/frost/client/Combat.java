package dev.frost.client;

import net.minecraft.client.Minecraft;
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.commands.arguments.EntityAnchorArgument;
import net.minecraft.util.Mth;
import net.minecraft.world.InteractionHand;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.LivingEntity;
import net.minecraft.world.entity.animal.Animal;
import net.minecraft.world.entity.decoration.ArmorStand;
import net.minecraft.world.entity.monster.Enemy;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.inventory.ClickType;
import net.minecraft.world.item.Items;
import net.minecraft.world.phys.AABB;
import net.minecraft.world.phys.Vec3;

public final class Combat {
    /** Поточна ціль KillAura (для Target HUD). */
    public static LivingEntity target;
    private static int totemCooldown;

    public static void reset() {
        target = null;
        totemCooldown = 0;
    }

    public static void autoTotem(Minecraft mc, Settings s) {
        if (totemCooldown > 0) {
            totemCooldown--;
            return;
        }
        LocalPlayer p = mc.player;
        if (!s.autoTotem || p.isSpectator() || p.getAbilities().instabuild) return;
        if (p.getHealth() + p.getAbsorptionAmount() > s.totemHealth) return;
        if (p.getOffhandItem().is(Items.TOTEM_OF_UNDYING)) return;
        // не чіпаємо інвентар, поки відкрита скриня тощо
        if (p.containerMenu != p.inventoryMenu || !p.containerMenu.getCarried().isEmpty()) return;

        for (int i = 0; i < 36; i++) {
            if (p.getInventory().items.get(i).is(Items.TOTEM_OF_UNDYING)) {
                int menuSlot = i < 9 ? i + 36 : i; // хотбар у меню має слоти 36..44
                // кнопка 40 = обмін із другою рукою
                mc.gameMode.handleInventoryMouseClick(p.inventoryMenu.containerId, menuSlot, 40, ClickType.SWAP, p);
                totemCooldown = 5;
                return;
            }
        }
    }

    public static void killAura(Minecraft mc, Settings s) {
        LocalPlayer p = mc.player;
        target = null;
        if (!s.killAura || mc.screen != null || !p.isAlive() || p.isSpectator()) return;

        double best = s.auraRange * s.auraRange;
        Vec3 eye = p.getEyePosition();
        for (Entity e : mc.level.entitiesForRendering()) {
            if (!(e instanceof LivingEntity living) || !valid(p, living, s)) continue;
            // відстань до найближчої точки хітбокса
            AABB box = e.getBoundingBox();
            double d = eye.distanceToSqr(
                    Mth.clamp(eye.x, box.minX, box.maxX),
                    Mth.clamp(eye.y, box.minY, box.maxY),
                    Mth.clamp(eye.z, box.minZ, box.maxZ));
            if (d <= best && inFov(p, living, s.auraFov) && p.hasLineOfSight(e)) {
                best = d;
                target = living;
            }
        }
        if (target == null) return;
        LivingEntity primary = target;

        if (s.auraRotate) {
            p.lookAt(EntityAnchorArgument.Anchor.EYES, target.getBoundingBox().getCenter());
        }
        // б'ємо тільки з повною шкалою атаки і коли не їмо / не блокуємо
        if (p.getAttackStrengthScale(0.5f) >= 1.0f && !p.isUsingItem()) {
            mc.gameMode.attack(p, primary);
            if (s.auraMulti) {
                // ще до двох цілей у межах дальності тим самим ударом
                int extra = 0;
                for (Entity e : mc.level.entitiesForRendering()) {
                    if (extra >= 2) break;
                    if (e != primary && e instanceof LivingEntity living && valid(p, living, s)
                            && eye.distanceTo(e.getBoundingBox().getCenter()) <= s.auraRange && p.hasLineOfSight(e)) {
                        mc.gameMode.attack(p, living);
                        extra++;
                    }
                }
            }
            p.swing(InteractionHand.MAIN_HAND);
        }
    }

    private static boolean inFov(LocalPlayer p, LivingEntity e, double fov) {
        if (fov >= 360) return true;
        Vec3 to = e.getBoundingBox().getCenter().subtract(p.getEyePosition()).normalize();
        return p.getViewVector(1f).dot(to) >= Math.cos(Math.toRadians(fov / 2));
    }

    public static void preset(Settings s, boolean rage) {
        s.auraRange = rage ? 4.5 : 3.0;
        s.auraFov = rage ? 360 : 90;
        s.auraRotate = rage;
        s.auraMulti = rage;
        s.auraPlayers = rage;
        s.auraMobs = true;
        s.auraAnimals = false;
    }

    private static boolean valid(LocalPlayer self, LivingEntity e, Settings s) {
        if (e == self || !e.isAlive() || e instanceof ArmorStand || e.isInvisible() || self.isAlliedTo(e)) return false;
        if (e instanceof Player other) return s.auraPlayers && !other.isCreative() && !other.isSpectator();
        if (e instanceof Enemy) return s.auraMobs;
        if (e instanceof Animal) return s.auraAnimals;
        return false;
    }
}
