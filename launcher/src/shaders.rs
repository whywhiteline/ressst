//! Automatic Oculus and E-LITE shader-pack installation.
use std::{fs, io::Read, path::Path};

const PROJECT: &str = "lite-shaders";
const MAX_PACK_BYTES: u64 = 128 << 20;

fn config_value(line: &str, key: &str) -> Option<String> {
    let (name, value) = line.trim().split_once('=')?;
    (name.trim() == key).then(|| value.trim().to_owned())
}

fn configure_oculus(game_dir: &Path, pack_name: &str) -> Result<(), String> {
    let config_dir = game_dir.join("config");
    fs::create_dir_all(&config_dir).map_err(|e| e.to_string())?;

    // Oculus 1.20.1 reads config/oculus.properties (not iris.properties).
    // Migrate the toggle written by the earlier Frost build, which used the
    // wrong filename, while keeping every setting in the real Oculus file.
    let path = config_dir.join("oculus.properties");
    let legacy_path = config_dir.join("iris.properties");
    let legacy_source = fs::read_to_string(&legacy_path).unwrap_or_default();
    let is_old_frost_file = legacy_source.contains("Frost Client shader toggle");
    let legacy_enabled = if is_old_frost_file {
        legacy_source.lines().find_map(|line| config_value(line, "enableShaders"))
    } else {
        None
    };
    let mut source = fs::read_to_string(&path).unwrap_or_default();
    let migrating_legacy = source.is_empty() && is_old_frost_file;
    if migrating_legacy {
        source = legacy_source.clone();
    }

    let mut lines: Vec<String> = Vec::new();
    let mut has_pack = false;
    let mut replaced_old_makeup_default = false;
    let mut has_enabled = false;
    let mut has_shadow_distance = false;
    let mut has_color_space = false;

    for line in source.lines() {
        if let Some(value) = config_value(line, "shaderPack") {
            has_pack = true;
            let lower = value.to_ascii_lowercase();
            if value.is_empty() || lower.contains("makeup") {
                replaced_old_makeup_default = lower.contains("makeup");
                lines.push(format!("shaderPack={pack_name}"));
            } else {
                lines.push(line.to_owned());
            }
        } else if config_value(line, "enableShaders").is_some() {
            has_enabled = true;
            if let Some(enabled) = &legacy_enabled {
                lines.push(format!("enableShaders={enabled}"));
            } else {
                lines.push(line.to_owned());
            }
        } else if let Some(value) = config_value(line, "maxShadowRenderDistance") {
            has_shadow_distance = true;
            if (migrating_legacy || replaced_old_makeup_default) && value == "8" {
                lines.push("maxShadowRenderDistance=4".to_owned());
            } else {
                lines.push(line.to_owned());
            }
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
        lines.push(format!("enableShaders={}", legacy_enabled.as_deref().unwrap_or("true")));
    }
    if !has_shadow_distance {
        lines.push("maxShadowRenderDistance=4".to_owned());
    }
    if !has_color_space {
        lines.push("colorSpace=SRGB".to_owned());
    }

    fs::write(&path, format!("{}\n", lines.join("\n")))
        .map_err(|e| format!("Could not configure Oculus: {e}"))?;

    if is_old_frost_file {
        fs::remove_file(&legacy_path).map_err(|e| format!("Could not remove obsolete Frost shader config: {e}"))?;
    }
    Ok(())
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
        .map_err(|e| format!("Could not fetch E-LITE versions: {e}"))?
        .into_json()
        .map_err(|e| format!("Modrinth returned an invalid response: {e}"))?;

    let list = versions.as_array().ok_or("Invalid E-LITE version list")?;
    let version = list
        .iter()
        .find(|v| v["version_type"] == "release" && v["game_versions"].as_array().is_some_and(|g| g.iter().any(|x| x.as_str() == Some("1.20.1"))))
        .or_else(|| list.iter().find(|v| v["game_versions"].as_array().is_some_and(|g| g.iter().any(|x| x.as_str() == Some("1.20.1")))))
        .ok_or("No E-LITE release compatible with Minecraft 1.20.1 was found")?;

    let files = version["files"].as_array().ok_or("E-LITE version contains no files")?;
    let file = files.iter().find(|f| f["primary"] == true).or(files.first()).ok_or("E-LITE version contains no ZIP file")?;
    let name = file["filename"].as_str().ok_or("E-LITE filename is missing")?;
    if !name.to_ascii_lowercase().ends_with(".zip") || name.contains(['/', '\\']) || name.contains("..") {
        return Err("Modrinth returned an invalid E-LITE filename".into());
    }
    let url = file["url"].as_str().ok_or("E-LITE download URL is missing")?;
    if !url.starts_with("https://") {
        return Err("Modrinth returned an unsafe E-LITE URL".into());
    }

    let mut bytes = Vec::new();
    agent.get(url).call()
        .map_err(|e| format!("Could not download E-LITE: {e}"))?
        .into_reader()
        .take(MAX_PACK_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("Could not read E-LITE download: {e}"))?;

    if bytes.len() as u64 > MAX_PACK_BYTES {
        return Err("E-LITE ZIP is too large for automatic download".into());
    }
    let expected = file["hashes"]["sha1"].as_str().ok_or("Modrinth did not provide an E-LITE SHA-1 hash")?;
    let actual = sha1_smol::Sha1::from(&bytes).digest().to_string();
    if actual != expected {
        return Err("E-LITE download failed SHA-1 verification".into());
    }

    let folder = game_dir.join("shaderpacks");
    fs::create_dir_all(&folder).map_err(|e| format!("Could not create shaderpacks folder: {e}"))?;
    let destination = folder.join(name);
    fs::write(&destination, bytes).map_err(|e| format!("Could not save E-LITE: {e}"))?;
    Ok(name.to_owned())
}

/// Installs Oculus, Embeddium and E-LITE 5.1 in the selected game directory.
pub fn install(game_dir: &Path) -> Result<String, String> {
    let mods_message = crate::boost::install_shader_support(game_dir)?;
    let folder = game_dir.join("shaderpacks");
    fs::create_dir_all(&folder).map_err(|e| format!("Could not create shaderpacks folder: {e}"))?;

    let existing = fs::read_dir(&folder)
        .ok()
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let lower = name.to_ascii_lowercase();
            (lower.contains("e-lite") && lower.ends_with(".zip")).then_some(name)
        })
        .next();

    let pack_name = match existing {
        Some(name) => name,
        None => download_shader_pack(game_dir)?,
    };
    configure_oculus(game_dir, &pack_name)?;

    Ok(format!("{mods_message}. E-LITE: {pack_name}; shaders can be toggled live in Frost menu."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrates_wrong_frost_config_and_preserves_shader_off() {
        let dir = std::env::temp_dir().join(format!("frost-oculus-{}", std::process::id()));
        let config = dir.join("config");
        fs::create_dir_all(&config).unwrap();
        fs::write(
            config.join("iris.properties"),
            "#Frost Client shader toggle (restart Minecraft to apply)\nshaderPack=MakeUp - Ultra Fast.zip\nenableShaders=false\nmaxShadowRenderDistance=8\ncustomOption=keep\n",
        ).unwrap();

        configure_oculus(&dir, "E-LITE shaders 5.1.zip").unwrap();
        let result = fs::read_to_string(config.join("oculus.properties")).unwrap();
        assert!(result.contains("shaderPack=E-LITE shaders 5.1.zip"));
        assert!(result.contains("enableShaders=false"));
        assert!(result.contains("maxShadowRenderDistance=4"));
        assert!(result.contains("customOption=keep"));
        assert!(!config.join("iris.properties").exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn preserves_custom_pack_and_shadow_settings_while_migrating_toggle() {
        let dir = std::env::temp_dir().join(format!("frost-oculus-custom-{}", std::process::id()));
        let config = dir.join("config");
        fs::create_dir_all(&config).unwrap();
        fs::write(
            config.join("oculus.properties"),
            "shaderPack=MyCustomShader.zip\nenableShaders=true\nmaxShadowRenderDistance=12\n",
        ).unwrap();
        fs::write(
            config.join("iris.properties"),
            "#Frost Client shader toggle (restart Minecraft to apply)\nenableShaders=false\n",
        ).unwrap();

        configure_oculus(&dir, "E-LITE shaders 5.1.zip").unwrap();
        let result = fs::read_to_string(config.join("oculus.properties")).unwrap();
        assert!(result.contains("shaderPack=MyCustomShader.zip"));
        assert!(result.contains("enableShaders=false"));
        assert!(result.contains("maxShadowRenderDistance=12"));
        assert!(!config.join("iris.properties").exists());
        fs::remove_dir_all(dir).unwrap();
    }
}
