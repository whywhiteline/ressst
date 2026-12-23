package dev.frost.client;

import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import net.minecraftforge.fml.loading.FMLPaths;

import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.Properties;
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
    // visuals
    public boolean shadersEnabled = true; // Oculus reads this on game startup; relaunch required.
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

    private static Path irisFile() {
        return FMLPaths.CONFIGDIR.get().resolve("iris.properties");
    }

    private static boolean readShadersEnabled() {
        Path path = irisFile();
        if (!Files.exists(path)) return true;
        Properties properties = new Properties();
        try (InputStream input = Files.newInputStream(path)) {
            properties.load(input);
            return !"false".equalsIgnoreCase(properties.getProperty("enableShaders", "true"));
        } catch (IOException | RuntimeException e) {
            FrostClient.LOGGER.warn("Could not read Iris shader settings", e);
            return true;
        }
    }

    /**
     * Writes Oculus/Iris' supported switch. Oculus reads it at startup, so the
     * player must restart Minecraft for the renderer pipeline to be rebuilt.
     */
    public static void setShadersEnabled(boolean enabled) {
        INSTANCE.shadersEnabled = enabled;
        Path path = irisFile();
        Properties properties = new Properties();
        if (Files.exists(path)) {
            try (InputStream input = Files.newInputStream(path)) {
                properties.load(input);
            } catch (IOException e) {
                FrostClient.LOGGER.warn("Could not load Iris settings before changing shader state", e);
                return;
            }
        }
        properties.setProperty("enableShaders", Boolean.toString(enabled));
        try {
            Files.createDirectories(path.getParent());
            try (OutputStream output = Files.newOutputStream(path)) {
                properties.store(output, "Frost Client shader toggle (restart Minecraft to apply)");
            }
        } catch (IOException e) {
            FrostClient.LOGGER.warn("Could not save Iris shader state", e);
        }
    }

    private static Settings load() {
        Settings settings = new Settings();
        try {
            if (Files.exists(file())) {
                Settings saved = GSON.fromJson(Files.readString(file(), StandardCharsets.UTF_8), Settings.class);
                if (saved != null) settings = saved;
            }
        } catch (IOException | RuntimeException e) {
            FrostClient.LOGGER.warn("Could not read settings", e);
        }
        // The renderer's own config is authoritative for whether shaders are enabled.
        settings.shadersEnabled = readShadersEnabled();
        return settings;
    }

    public static void save() {
        try {
            Files.writeString(file(), GSON.toJson(INSTANCE), StandardCharsets.UTF_8);
        } catch (IOException e) {
            FrostClient.LOGGER.warn("Could not save settings", e);
        }
    }
}
