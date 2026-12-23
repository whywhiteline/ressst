//! Automatic Oculus and E-LITE shader-pack installation.
use std::{fs, io::Read, path::Path};

const PROJECT: &str = "lite-shaders";
const MAX_PACK_BYTES: u64 = 128 << 20;

fn config_value(line: &str, key: &str) -> Option<String> {
    let (name, value) = line.trim().split_once('=')?;
    (name.trim() == key).then(|| value.trim().to_owned())
}

fn configure_iris(game_dir: &Path, pack_name: &str) -> Result<(), String> {
    let config_dir = game_dir.join("config");
    fs::create_dir_all(&config_dir).map_err(|e| e.to_string())?;

    // Oculus 1.8.0 reads config/iris.properties. Migrate the old Frost Client
    // config filename if it exists, without discarding user-defined options.
    let path = config_dir.join("iris.properties");
    let legacy_path = config_dir.join("oculus.properties");
    let migrating_legacy = !path.exists() && legacy_path.exists();
    let source = fs::read_to_string(&path)
        .or_else(|_| fs::read_to_string(&legacy_path))
        .unwrap_or_default();

    let mut lines: Vec<String> = Vec::new();
    let mut has_pack = false;
    let mut has_enabled = false;
    let mut has_shadow_distance = false;
    let mut has_color_space = false;

    for line in source.lines() {
        if let Some(value) = config_value(line, "shaderPack") {
            has_pack = true;
            let lower = value.to_ascii_lowercase();
            // Replace only the old Frost MakeUp default. Keep any pack the
            // user selected manually.
            if value.is_empty() || lower.contains("makeup") {
                lines.push(format!("shaderPack={pack_name}"));
            } else {
                lines.push(line.to_owned());
            }
        } else if config_value(line, "enableShaders").is_some() {
            has_enabled = true;
            lines.push(line.to_owned());
        } else if let Some(value) = config_value(line, "maxShadowRenderDistance") {
            has_shadow_distance = true;
            // The old Frost default was 8. Use a lighter 4-chunk default
            // when migrating that generated value, but preserve custom values.
            if migrating_legacy && value == "8" {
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
        lines.push("enableShaders=true".to_owned());
    }
    if !has_shadow_distance {
        // Conservative shadow distance for integrated graphics.
        lines.push("maxShadowRenderDistance=4".to_owned());
    }
    if !has_color_space {
        lines.push("colorSpace=SRGB".to_owned());
    }

    fs::write(path, format!("{}\n", lines.join("\n")))
        .map_err(|e| format!("Could not configure Oculus/Iris: {e}"))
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
    configure_iris(game_dir, &pack_name)?;

    Ok(format!("{mods_message}. E-LITE: {pack_name}; shaders can be switched in Frost menu (restart required)."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrates_legacy_config_and_preserves_shader_off_and_custom_options() {
        let dir = std::env::temp_dir().join(format!("frost-iris-{}", std::process::id()));
        let config = dir.join("config");
        fs::create_dir_all(&config).unwrap();
        fs::write(
            config.join("oculus.properties"),
            "shaderPack=MakeUp - Ultra Fast.zip\nenableShaders=false\nmaxShadowRenderDistance=8\ncustomOption=keep\n",
        ).unwrap();

        configure_iris(&dir, "E-LITE shaders 5.1.zip").unwrap();
        let result = fs::read_to_string(config.join("iris.properties")).unwrap();
        assert!(result.contains("shaderPack=E-LITE shaders 5.1.zip"));
        assert!(result.contains("enableShaders=false"));
        assert!(result.contains("maxShadowRenderDistance=4"));
        assert!(result.contains("customOption=keep"));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn preserves_custom_shader_pack_and_user_settings() {
        let dir = std::env::temp_dir().join(format!("frost-iris-custom-{}", std::process::id()));
        let config = dir.join("config");
        fs::create_dir_all(&config).unwrap();
        fs::write(
            config.join("iris.properties"),
            "shaderPack=MyCustomShader.zip\nenableShaders=true\nmaxShadowRenderDistance=12\n",
        ).unwrap();

        configure_iris(&dir, "E-LITE shaders 5.1.zip").unwrap();
        let result = fs::read_to_string(config.join("iris.properties")).unwrap();
        assert!(result.contains("shaderPack=MyCustomShader.zip"));
        assert!(result.contains("maxShadowRenderDistance=12"));
        fs::remove_dir_all(dir).unwrap();
    }
}
