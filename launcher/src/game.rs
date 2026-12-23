//! Minecraft folder setup and external launcher integration.
use crate::skin::Skin;
use std::{fs, path::{Path, PathBuf}};

pub const MOD_JAR: &str = "frostclient-1.0.0.jar";

fn appdata() -> PathBuf {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()))
}

pub fn default_dir() -> PathBuf {
    appdata().join(".minecraft")
}

fn config_path() -> PathBuf {
    appdata().join("FrostClient").join("launcher.json")
}

#[derive(Default, Clone)]
pub struct Config {
    pub nick: String,
    pub dir: String,
    /// Custom Minecraft launcher executable (empty = official launcher).
    pub launcher: String,
    /// Memory in GB for the official launcher profile.
    pub ram: u32,
}

pub fn load_config() -> Config {
    let v: serde_json::Value = fs::read(config_path())
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    let get = |k: &str| v[k].as_str().unwrap_or("").to_string();
    let ram = v["ram"].as_u64().unwrap_or(4).clamp(2, 16) as u32;
    Config { nick: get("nick"), dir: get("dir"), launcher: get("launcher"), ram }
}

pub fn save_config(c: &Config) {
    let path = config_path();
    if let Some(p) = path.parent() {
        let _ = fs::create_dir_all(p);
    }
    let v = serde_json::json!({ "nick": c.nick, "dir": c.dir, "launcher": c.launcher, "ram": c.ram });
    let _ = fs::write(path, v.to_string());
}

/// Last nickname from usercache.json (passwords and tokens are never read).
pub fn detect_nick(dir: &Path) -> Option<String> {
    let list: Vec<serde_json::Value> = serde_json::from_slice(&fs::read(dir.join("usercache.json")).ok()?).ok()?;
    list.iter()
        .max_by_key(|e| e["expiresOn"].as_str().unwrap_or("").to_string())
        .and_then(|e| e["name"].as_str().map(String::from))
}

pub fn load_saved_skin(dir: &Path) -> Option<Skin> {
    let folder = dir.join("frostclient");
    let bytes = fs::read(folder.join("skin.png")).ok()?;
    let slim = fs::read(folder.join("skin.json"))
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .map(|v| v["slim"].as_bool().unwrap_or(false))
        .unwrap_or(false);
    crate::skin::from_bytes(&bytes, slim).ok()
}

pub fn save_skin(dir: &Path, skin: &Skin) -> Result<(), String> {
    let folder = dir.join("frostclient");
    fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    skin.img.save(folder.join("skin.png")).map_err(|e| e.to_string())?;
    fs::write(folder.join("skin.json"), serde_json::json!({ "slim": skin.slim }).to_string())
        .map_err(|e| e.to_string())
}

/// Find Forge 1.20.1 regardless of the version folder name.
pub fn find_forge(dir: &Path) -> Option<String> {
    let mut found: Vec<String> = fs::read_dir(dir.join("versions"))
        .ok()?
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let json = fs::read_to_string(e.path().join(format!("{name}.json"))).unwrap_or_default();
            let lower = name.to_lowercase();
            let forge = (lower.contains("forge") && !lower.contains("neoforge"))
                || json.contains("net.minecraftforge");
            let version = lower.contains("1.20.1") || json.contains("\"1.20.1\"");
            (forge && version).then_some(name)
        })
        .collect();
    found.sort();
    found.pop()
}

/// Some launchers keep a separate game directory for each version.
pub fn instance_dir(dir: &Path) -> PathBuf {
    if let Some(name) = find_forge(dir) {
        let own = dir.join("versions").join(name);
        if own.join("mods").is_dir() {
            return own;
        }
    }
    dir.to_path_buf()
}

pub fn mod_installed(dir: &Path) -> bool {
    instance_dir(dir).join("mods").join(MOD_JAR).is_file()
}

#[cfg(bundled_mod)]
const BUNDLED: Option<&[u8]> = Some(include_bytes!("../assets/frostclient.jar"));
#[cfg(not(bundled_mod))]
const BUNDLED: Option<&[u8]> = None;

fn find_jar() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    // поряд з exe або в mod/build/libs на кілька рівнів вище
    exe.ancestors().skip(1).take(5)
        .flat_map(|d| [d.join(MOD_JAR), d.join("mod/build/libs").join(MOD_JAR)])
        .find(|p| p.is_file())
}

pub fn install_mod(dir: &Path) -> Result<(), String> {
    // Match the Forge profile's effective game directory when the launcher
    // stores a dedicated mods folder alongside a version profile.
    let mods = instance_dir(dir).join("mods");
    let target = mods.join(MOD_JAR);
    let bytes = match BUNDLED {
        Some(b) => b.to_vec(),
        None => match find_jar() {
            Some(jar) => fs::read(jar).map_err(|e| e.to_string())?,
            None if target.is_file() => return Ok(()),
            None => return Err("The Frost Client mod is missing from this build".into()),
        },
    };
    if fs::read(&target).is_ok_and(|old| old == bytes) {
        return Ok(());
    }
    fs::create_dir_all(&mods).map_err(|e| e.to_string())?;
    fs::write(target, bytes).map_err(|e| format!("Could not write the mod (is Minecraft still running?): {e}"))
}

/// ISO-8601 (UTC) без сторонніх бібліотек.
fn iso_time(secs: u64) -> String {
    let (days, rem) = ((secs / 86400) as i64, secs % 86400);
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.000Z", rem / 3600, rem % 3600 / 60, rem % 60)
}

/// Додає в офіційний лаунчер профіль "Frost Client" і робить його останнім використаним,
/// щоб лишалось тільки натиснути Play. Інші профілі не чіпає.
pub fn write_profile(dir: &Path, ram: u32) -> Result<bool, String> {
    let Some(version) = find_forge(dir) else { return Ok(false) };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| iso_time(d.as_secs()))
        .map_err(|e| e.to_string())?;
    let mut written = false;
    for name in ["launcher_profiles.json", "launcher_profiles_microsoft_store.json"] {
        let path = dir.join(name);
        let Ok(bytes) = fs::read(&path) else { continue };
        let mut json: serde_json::Value =
            serde_json::from_slice(&bytes).map_err(|e| format!("{name} is corrupted: {e}"))?;
        if !json["profiles"].is_object() {
            continue;
        }
        let backup = dir.join(format!("{name}.before-frost"));
        if !backup.exists() {
            fs::write(&backup, &bytes).map_err(|e| e.to_string())?;
        }
        let mut profile = serde_json::json!({
            "name": "Frost Client",
            "type": "custom",
            "icon": "Diamond_Block",
            "created": now,
            "lastUsed": now,
            "lastVersionId": version,
            "javaArgs": format!("-Xmx{ram}G -XX:+UseG1GC -XX:+ParallelRefProcEnabled -XX:MaxGCPauseMillis=50"),
        });
        let instance = instance_dir(dir);
        if instance != dir {
            profile["gameDir"] = instance.to_string_lossy().into_owned().into();
        }
        json["profiles"]["frost-client"] = profile;
        let text = serde_json::to_vec_pretty(&json).map_err(|e| e.to_string())?;
        fs::write(&path, text).map_err(|e| e.to_string())?;
        written = true;
    }
    Ok(written)
}

pub fn open_game_launcher(custom: &str) -> Result<(), String> {
    use std::process::Command;
    let start = |exe: &Path| -> Result<(), String> {
        let mut cmd = if exe.extension().is_some_and(|x| x.eq_ignore_ascii_case("jar")) {
            let mut c = Command::new("javaw");
            c.arg("-jar").arg(exe);
            c
        } else {
            Command::new(exe)
        };
        if let Some(parent) = exe.parent() {
            cmd.current_dir(parent);
        }
        cmd.spawn().map(|_| ()).map_err(|e| format!("Could not start the launcher: {e}"))
    };
    if !custom.is_empty() {
        return start(Path::new(custom));
    }
    for var in ["ProgramFiles(x86)", "ProgramFiles"] {
        if let Some(root) = std::env::var_os(var) {
            let exe = PathBuf::from(root).join("Minecraft Launcher").join("MinecraftLauncher.exe");
            if exe.is_file() {
                return start(&exe);
            }
        }
    }
    Err("Choose a Minecraft launcher executable in Settings".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_profile_and_keeps_others() {
        assert_eq!(iso_time(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(iso_time(1_709_164_800), "2024-02-29T00:00:00.000Z");
        let dir = std::env::temp_dir().join(format!("frost-prof-{}", std::process::id()));
        fs::create_dir_all(dir.join("versions/Forge 1.20.1")).unwrap();
        fs::write(dir.join("launcher_profiles.json"), r#"{"profiles":{"a":{"name":"mine"}}}"#).unwrap();
        assert!(write_profile(&dir, 6).unwrap());
        let v: serde_json::Value = serde_json::from_slice(&fs::read(dir.join("launcher_profiles.json")).unwrap()).unwrap();
        assert_eq!(v["profiles"]["a"]["name"], "mine");
        assert_eq!(v["profiles"]["frost-client"]["lastVersionId"], "Forge 1.20.1");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn finds_custom_forge_folder_and_installs_there() {
        let dir = std::env::temp_dir().join(format!("frost-test-{}", std::process::id()));
        let ver = dir.join("versions").join("Forge 1.20.1");
        fs::create_dir_all(&ver).unwrap();
        assert_eq!(find_forge(&dir).as_deref(), Some("Forge 1.20.1"));
        assert_eq!(instance_dir(&dir), dir);
        fs::create_dir_all(ver.join("mods")).unwrap();
        assert_eq!(instance_dir(&dir), ver);
        fs::remove_dir_all(dir).unwrap();
    }
}
