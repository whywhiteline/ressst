//! Встановлення модів швидкодії з Modrinth (офіційне API для лаунчерів).
use std::{fs, io::Read, path::Path};

/// (проєкт на Modrinth, назва, за чим впізнати вже встановлений чи несумісний jar)
const MODS: [(&str, &str, &[&str]); 4] = [
    ("embeddium", "Embeddium", &["embeddium", "rubidium", "optifine"]),
    ("ferrite-core", "FerriteCore", &["ferritecore"]),
    ("modernfix", "ModernFix", &["modernfix"]),
    ("entityculling", "EntityCulling", &["entityculling"]),
];

fn present(mods: &Path, markers: &[&str]) -> bool {
    fs::read_dir(mods).is_ok_and(|d| {
        d.flatten().any(|e| {
            let name = e.file_name().to_string_lossy().to_lowercase();
            name.ends_with(".jar") && markers.iter().any(|m| name.contains(m))
        })
    })
}

fn download(agent: &ureq::Agent, slug: &str, mods: &Path) -> Result<(), String> {
    let url = format!("https://api.modrinth.com/v2/project/{slug}/version");
    let versions: serde_json::Value = agent
        .get(&url)
        .query("loaders", r#"["forge"]"#)
        .query("game_versions", r#"["1.20.1"]"#)
        .call()
        .map_err(|e| e.to_string())?
        .into_json()
        .map_err(|e| e.to_string())?;
    let list = versions.as_array().ok_or("invalid response")?;
    // спершу стабільні релізи, найновіший іде першим
    let version = list.iter().find(|v| v["version_type"] == "release").or(list.first()).ok_or("no compatible version for Minecraft 1.20.1")?;
    let files = version["files"].as_array().ok_or("no files were returned")?;
    let file = files.iter().find(|f| f["primary"] == true).or(files.first()).ok_or("немає файлів")?;
    let name = file["filename"].as_str().ok_or("filename is missing")?;
    if name.contains(['/', '\\']) || !name.ends_with(".jar") {
        return Err("unsafe filename returned by Modrinth".into());
    }
    let mut bytes = Vec::new();
    agent
        .get(file["url"].as_str().ok_or("download URL is missing")?)
        .call()
        .map_err(|e| e.to_string())?
        .into_reader()
        .take(64 << 20)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if Some(sha1_smol::Sha1::from(&bytes).digest().to_string().as_str()) != file["hashes"]["sha1"].as_str() {
        return Err("downloaded file failed SHA-1 verification".into());
    }
    fs::write(mods.join(name), bytes).map_err(|e| e.to_string())
}

pub fn install(game_dir: &Path) -> Result<String, String> {
    let mods = game_dir.join("mods");
    fs::create_dir_all(&mods).map_err(|e| e.to_string())?;
    let agent = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(60))
        .user_agent("whywhiteline/FrostClient")
        .build();
    let (mut added, mut kept, mut failed) = (Vec::new(), Vec::new(), Vec::new());
    for (slug, name, markers) in MODS {
        if present(&mods, markers) {
            kept.push(name);
        } else {
            match download(&agent, slug, &mods) {
                Ok(()) => added.push(name),
                Err(e) => failed.push(format!("{name}: {e}")),
            }
        }
    }
    if !failed.is_empty() {
        return Err(format!("Installation failed: {}", failed.join("; ")));
    }
    Ok(match (added.is_empty(), kept.is_empty()) {
        (true, _) => "Performance mods (or OptiFine) are already installed".into(),
        (false, true) => format!("Installed: {}", added.join(", ")),
        (false, false) => format!("Installed: {}. Already present: {}", added.join(", "), kept.join(", ")),
    })
}

/// Installs only the renderer required by shader packs and its Forge optimization dependency.
pub fn install_shader_support(game_dir: &Path) -> Result<String, String> {
    let mods = game_dir.join("mods");
    fs::create_dir_all(&mods).map_err(|e| e.to_string())?;
    let agent = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(60))
        .user_agent("FrostClient/1.0 (https://github.com/whywhiteline/ressst)")
        .build();
    let required: [(&str, &str, &[&str]); 2] = [
        ("embeddium", "Embeddium", &["embeddium", "rubidium"]),
        ("oculus", "Oculus", &["oculus"]),
    ];
    let mut installed = Vec::new();
    let mut already = Vec::new();
    for (slug, name, markers) in required {
        if present(&mods, markers) {
            already.push(name);
        } else {
            download(&agent, slug, &mods)?;
            installed.push(name);
        }
    }
    Ok(match (installed.is_empty(), already.is_empty()) {
        (true, _) => "Embeddium and Oculus are already installed".into(),
        (false, true) => format!("Встановлено: {}", installed.join(", ")),
        (false, false) => format!("Встановлено: {}. Уже були: {}", installed.join(", "), already.join(", ")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires internet access; runs on GitHub Actions"]
    fn downloads_all_mods() {
        let dir = std::env::temp_dir().join(format!("frost-boost-{}", std::process::id()));
        let message = install(&dir).unwrap();
        println!("{message}");
        for f in fs::read_dir(dir.join("mods")).unwrap().flatten() {
            println!("{}", f.file_name().to_string_lossy());
        }
        assert!(install(&dir).unwrap().contains("already installed"));
        fs::remove_dir_all(dir).unwrap();
    }
}
