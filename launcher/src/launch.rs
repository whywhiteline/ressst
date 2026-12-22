//! Direct Minecraft launch with Microsoft device-code authentication.
use crust_core::authenticator::{Account, Authenticator};
use crust_core::foundation::events::Event;
use crust_core::launcher::{Launch, LaunchOptions, LoaderKind};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::runtime::Builder;

type Notify = Arc<dyn Fn(String) + Send + Sync>;

fn account_path() -> PathBuf {
    let appdata = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."));
    appdata.join("FrostClient").join("account.json")
}

fn load_account(path: &Path) -> Option<Account> {
    let bytes = fs::read(path).ok()?;
    serde_json::from_slice(&bytes).ok()
}

fn save_account(path: &Path, account: &Account) -> Result<(), String> {
    let parent = path.parent().ok_or("Не вдалося визначити папку облікового запису")?;
    fs::create_dir_all(parent).map_err(|e| format!("Не вдалося створити папку входу: {e}"))?;
    let bytes = serde_json::to_vec_pretty(account).map_err(|e| e.to_string())?;
    fs::write(path, bytes).map_err(|e| format!("Не вдалося зберегти Microsoft-сесію: {e}"))
}

fn open_browser(url: &str) {
    #[cfg(target_os = "windows")]
    let _ = Command::new("rundll32.exe")
        .args(["url.dll,FileProtocolHandler", url])
        .spawn();

    #[cfg(target_os = "macos")]
    let _ = Command::new("open").arg(url).spawn();

    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = Command::new("xdg-open").arg(url).spawn();
}

async fn authenticate(auth: &Authenticator, notify: &Notify) -> Result<Account, String> {
    let path = account_path();

    if let Some(stored) = load_account(&path) {
        notify("Оновлюю Microsoft-сесію…".into());
        if let Ok(account) = auth.refresh(&stored).await {
            save_account(&path, &account)?;
            return Ok(account);
        }
    }

    notify("Потрібен вхід у Microsoft. Відкриваю офіційну сторінку…".into());
    let flow = auth.device_code().await.map_err(|e| format!("Не вдалося почати вхід Microsoft: {e}"))?;
    let verification_url = flow.verification_uri_complete();
    notify(format!(
        "Підтверди вхід у браузері: {} · Код: {}",
        flow.verification_uri(),
        flow.user_code()
    ));
    open_browser(&verification_url);

    let account = flow.wait().await.map_err(|e| format!("Помилка входу Microsoft: {e}"))?;
    save_account(&path, &account)?;
    Ok(account)
}

async fn run(game_dir: PathBuf, ram_gb: u32, notify: Notify) -> Result<(), String> {
    notify("Перевіряю файли Frost Client…".into());
    crate::game::install_mod(&game_dir)?;
    notify("Встановлюю Oculus та shader pack…".into());
    let shader_message = crate::shaders::install(&game_dir)?;
    notify(shader_message);

    let auth = Authenticator::new().map_err(|e| format!("Не вдалося підготувати Microsoft-вхід: {e}"))?;
    let account = authenticate(&auth, &notify).await?;

    notify("Готую Minecraft 1.20.1 та Forge 47.3.0…".into());
    let mut options = LaunchOptions::new(&game_dir, "1.20.1");
    options.loader.kind = Some(LoaderKind::Forge);
    options.loader.build = "47.3.0".to_owned();
    options.loader.enable = true;
    options.loader.path = "./".to_owned();
    options.memory.min = "1G".to_owned();
    options.memory.max = format!("{}G", ram_gb.clamp(2, 16));
    options.download_concurrency = 8;
    options.ignore_log4j = true;
    options.detached = true;

    let last_event = Arc::new(Mutex::new(None::<Instant>));
    let event_notify = notify.clone();
    let event_last = last_event.clone();
    let events: Arc<dyn Fn(Event) + Send + Sync> = Arc::new(move |event| {
        let message = match event {
            Event::Progress { downloaded, total, element } => {
                let pct = if total == 0 { 0.0 } else { downloaded as f64 * 100.0 / total as f64 };
                Some(format!("Завантаження {element}: {pct:.0}%"))
            }
            Event::Check { checked, total, element } => {
                Some(format!("Перевірка {element}: {checked}/{total}"))
            }
            Event::Extract(message) => Some(format!("Розпаковую: {message}")),
            Event::Patch(line) => Some(line),
            Event::Error(message) => Some(format!("Помилка: {message}")),
            Event::Speed(_) | Event::Estimated(_) => None,
        };

        if let Some(message) = message {
            let force = message.starts_with("Помилка:");
            let mut last = event_last.lock().unwrap_or_else(|e| e.into_inner());
            if force || last.is_none_or(|instant| instant.elapsed() >= Duration::from_millis(350)) {
                *last = Some(Instant::now());
                event_notify(message);
            }
        }
    });

    let launch = Launch::new(options, account)
        .map_err(|e| format!("Не вдалося створити запуск Minecraft: {e}"))?
        .with_events(events);

    notify("Завантажую або перевіряю Minecraft, Java та Forge…".into());
    let mut child = launch.run().await.map_err(|e| format!("Не вдалося запустити Minecraft: {e}"))?;
    notify("Minecraft запущено".into());

    let exit = child.wait().await.map_err(|e| format!("Помилка процесу Minecraft: {e}"))?;
    if exit.success() {
        Ok(())
    } else {
        Err(format!("Minecraft завершився з кодом {}", exit.code().map_or_else(|| "невідомо".into(), |code| code.to_string())))
    }
}

/// Starts Minecraft directly, without opening another launcher.
pub fn launch_game(
    game_dir: &Path,
    ram_gb: u32,
    notify: impl Fn(String) + Send + Sync + 'static,
) -> Result<(), String> {
    let runtime = Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("Не вдалося створити середовище запуску: {e}"))?;
    runtime.block_on(run(game_dir.to_path_buf(), ram_gb, Arc::new(notify)))
}
