package dev.frost.client;

import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import net.minecraftforge.fml.loading.FMLPaths;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;

/** Усі налаштування, зберігаються в config/frostclient.json. */
public final class Settings {
    // бій
    public boolean killAura = false;
    public double auraRange = 3.0;
    public boolean auraPlayers = false;
    public boolean auraMobs = true;
    public boolean auraAnimals = false;
    public boolean auraRotate = false;
    public double auraFov = 360;
    public boolean auraMulti = false;
    public boolean autoTotem = true;
    public double totemHealth = 8.0;
    // візуал
    public boolean snow = true;
    public double snowAmount = 12;
    public boolean blackSky = false;
    public boolean noRain = false;
    public boolean fullbright = false;
    public boolean forceNight = false;
    public boolean trail = false;
    public boolean hitEffects = true;
    public boolean vignette = false;
    // інше
    public boolean hud = true;
    public boolean targetHud = true;
    public boolean rainbow = false;
    public boolean autoSprint = false;
    public boolean zoom = true;
    public double blurRadius = 8;
    public double dim = 0.35;
    // пошук
    public boolean xray = false;
    public double xrayRadius = 32;
    public java.util.List<String> xrayBlocks = new java.util.ArrayList<>(java.util.List.of(
            "minecraft:diamond_ore", "minecraft:deepslate_diamond_ore", "minecraft:ancient_debris"));
    public boolean playerEsp = false;
    public boolean chestEsp = false;
    public boolean chestLabel = true;
    /** Зсуви елементів HUD, перетягнутих при відкритому чаті. */
    public java.util.Map<String, int[]> hudPos = new java.util.HashMap<>();
    public java.util.List<String> myChests = new java.util.ArrayList<>();
    public boolean fpsUltra = false;
    public double boostDistance = 4;
    public boolean tracers = false;
    public boolean radar = false;
    // додатково
    public boolean fpsBoost = false;
    public double cullDistance = 32;
    public boolean keystrokes = false;
    public boolean crosshair = false;
    public boolean deathPoint = true;
    public boolean autoTool = false;
    /** Налаштування гри до увімкнення FPS буста. */
    public java.util.Map<String, String> savedVideo = null;
    /** Значення хмар до увімкнення чорного неба. */
    public String savedClouds = null;

    private static final Gson GSON = new GsonBuilder().setPrettyPrinting().create();
    public static Settings INSTANCE = load();

    private static Path file() {
        return FMLPaths.CONFIGDIR.get().resolve("frostclient.json");
    }

    private static Settings load() {
        try {
            if (Files.exists(file())) {
                Settings s = GSON.fromJson(Files.readString(file(), StandardCharsets.UTF_8), Settings.class);
                if (s != null) return s;
            }
        } catch (IOException | RuntimeException e) {
            FrostClient.LOGGER.warn("Не вдалося прочитати налаштування", e);
        }
        return new Settings();
    }

    public static void save() {
        try {
            Files.writeString(file(), GSON.toJson(INSTANCE), StandardCharsets.UTF_8);
        } catch (IOException e) {
            FrostClient.LOGGER.warn("Не вдалося зберегти налаштування", e);
        }
    }
}
