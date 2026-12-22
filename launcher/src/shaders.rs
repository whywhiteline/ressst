//! Automatic Oculus and lightweight shader-pack installation.
use std::{fs, io::Read, path::Path};

const PROJECT: &str = "makeup-ultra-fast-shaders";
const MAX_PACK_BYTES: u64 = 128 << 20;

fn config_value(line: &str, key: &str) -> Option<String> {
    let (name, value) = line.trim().split_once('=')?;
    (name.trim() == key).then(|| value.trim().to_owned())
}

fn configure_oculus(game_dir: &Path, pack_name: &str) -> Result<(), String> {
    let config_dir = game_dir.join("config");
    fs::create_dir_all(&config_dir).map_err(|e| e.to_string())?;
    let path = config_dir.join("oculus.properties");
    let source = fs::read_to_string(&path).unwrap_or_default();
    let mut lines: Vec<String> = Vec::new();
    let mut has_pack = false;
    let mut has_enabled = false;
    let mut has_shadow_distance = false;
    let mut has_color_space = false;

    for line in source.lines() {
        if let Some(value) = config_value(line, "shaderPack") {
            has_pack = true;
            if value.is_empty() {
                lines.push(format!("shaderPack={pack_name}"));
            } else {
                lines.push(line.to_owned());
            }
        } else if config_value(line, "enableShaders").is_some() {
            has_enabled = true;
            lines.push(line.to_owned());
        } else if config_value(line, "maxShadowRenderDistance").is_some() {
            has_shadow_distance = true;
            lines.push(line.to_owned());
        } else if config_value(line, "colorSpace").is_some() {
            has_color_space = true;
            lines.push(line.to_owned());
        } else {
            lines.push(line.to_owned());
        }
    }

    if !has_pack {
        lines.push(format!("shaderPack={pack_name}"));
    }
    if !has_enabled {
        lines.push("enableShaders=true".to_owned());
    }
    if !has_shadow_distance {
        // A conservative default for integrated GPUs; the user can raise it in-game.
        lines.push("maxShadowRenderDistance=8".to_owned());
    }
    if !has_color_space {
        lines.push("colorSpace=SRGB".to_owned());
    }

    fs::write(path, format!("{}\n", lines.join("\n"))).map_err(|e| format!("Не вдалося налаштувати Oculus: {e}"))
}

fn download_shader_pack(game_dir: &Path) -> Result<String, String> {
    let endpoint = format!("https://api.modrinth.com/v2/project/{PROJECT}/version");
    let agent = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(90))
        .user_agent("FrostClient/1.0 (https://github.com/whywhiteline/ressst)")
        .build();

    let versions: serde_json::Value = agent
        .get(&endpoint)
        .query("game_versions", r#"["1.20.1"]"#)
        .call()
        .map_err(|e| format!("Не вдалося отримати версії shader pack: {e}"))?
        .into_json()
        .map_err(|e| format!("Modrinth повернув некоректну відповідь: {e}"))?;

    let list = versions.as_array().ok_or("Некоректний список shader pack")?;
    let version = list
        .iter()
        .find(|v| v["version_type"] == "release" && v["game_versions"].as_array().is_some_and(|g| g.iter().any(|x| x.as_str() == Some("1.20.1"))))
        .or_else(|| list.iter().find(|v| v["game_versions"].as_array().is_some_and(|g| g.iter().any(|x| x.as_str() == Some("1.20.1")))))
        .ok_or("Для Minecraft 1.20.1 немає сумісної версії MakeUp - Ultra Fast")?;

    let files = version["files"].as_array().ok_or("У shader pack немає файлів")?;
    let file = files.iter().find(|f| f["primary"] == true).or(files.first()).ok_or("У shader pack немає ZIP-файлу")?;
    let name = file["filename"].as_str().ok_or("Не знайдено назву shader pack")?;
    if !name.to_ascii_lowercase().ends_with(".zip") || name.contains(['/', '\\']) || name.contains("..") {
        return Err("Modrinth повернув неприпустиму назву shader pack".into());
    }
    let url = file["url"].as_str().ok_or("Не знайдено посилання на shader pack")?;
    if !url.starts_with("https://") {
        return Err("Modrinth повернув небезпечне посилання на shader pack".into());
    }

    let mut bytes = Vec::new();
    agent.get(url).call()
        .map_err(|e| format!("Не вдалося завантажити shader pack: {e}"))?
        .into_reader()
        .take(MAX_PACK_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("Помилка читання shader pack: {e}"))?;

    if bytes.len() as u64 > MAX_PACK_BYTES {
        return Err("Shader pack завеликий для автоматичного завантаження".into());
    }
    let expected = file["hashes"]["sha1"].as_str().ok_or("Modrinth не надав SHA-1 файлу")?;
    let actual = sha1_smol::Sha1::from(&bytes).digest().to_string();
    if actual != expected {
        return Err("Shader pack пошкодився під час завантаження (SHA-1 не збігся)".into());
    }

    let folder = game_dir.join("shaderpacks");
    fs::create_dir_all(&folder).map_err(|e| format!("Не вдалося створити shaderpacks: {e}"))?;
    let destination = folder.join(name);
    fs::write(&destination, bytes).map_err(|e| format!("Не вдалося зберегти shader pack: {e}"))?;
    Ok(name.to_owned())
}

/// Installs Oculus, its rendering dependency, and MakeUp - Ultra Fast in the game's shaderpacks folder.
pub fn install(game_dir: &Path) -> Result<String, String> {
    let mods_message = crate::boost::install_shader_support(game_dir)?;
    let folder = game_dir.join("shaderpacks");
    fs::create_dir_all(&folder).map_err(|e| format!("Не вдалося створити папку shaderpacks: {e}"))?;

    let existing = fs::read_dir(&folder)
        .ok()
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            (name.to_ascii_lowercase().starts_with("makeup") && name.to_ascii_lowercase().ends_with(".zip"))
                .then_some(name)
        })
        .next();

    let pack_name = match existing {
        Some(name) => name,
        None => download_shader_pack(game_dir)?,
    };
    configure_oculus(game_dir, &pack_name)?;

    Ok(format!("{mods_message}. Shader pack: {pack_name} (Oculus увімкнений за замовчуванням)"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_missing_oculus_settings_but_preserves_user_selection() {
        let dir = std::env::temp_dir().join(format!("frost-oculus-{}", std::process::id()));
        fs::create_dir_all(dir.join("config")).unwrap();
        fs::write(dir.join("config/oculus.properties"), "shaderPack=\nenableShaders=false\ncustomOption=keep\n").unwrap();
        configure_oculus(&dir, "MakeUp.zip").unwrap();
        let result = fs::read_to_string(dir.join("config/oculus.properties")).unwrap();
        assert!(result.contains("shaderPack=MakeUp.zip"));
        assert!(result.contains("enableShaders=false"));
        assert!(result.contains("customOption=keep"));
        assert!(result.contains("maxShadowRenderDistance=8"));
        fs::remove_dir_all(dir).unwrap();
    }
}
