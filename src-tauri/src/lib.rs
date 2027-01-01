use chrono::Local;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use tauri::{Manager, State};

#[derive(Serialize, Deserialize, Clone)]
pub struct GameEntry {
    pub exe_name: String,
    pub exe_path: String,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct AppConfig {
    pub admin_password_hash: String,
    pub daily_limit_minutes: u32,
    pub games: Vec<GameEntry>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct AppState {
    pub date: String,
    pub seconds_played: u32,
}

#[derive(Serialize)]
pub struct StatusResponse {
    pub initialized: bool,
    pub date: String,
    pub daily_limit_minutes: u32,
    pub seconds_played: u32,
    pub games: Vec<GameEntry>,
}

pub struct SharedData {
    pub data_dir: Mutex<PathBuf>,
    pub file_lock: Mutex<()>,
}

fn today_key() -> String {
    Local::now().format("%Y-%m-%d").to_string()
}

fn hash_password(password: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(password.as_bytes());
    format!("{:x}", hasher.finalize())
}

fn config_path(dir: &Path) -> PathBuf {
    dir.join("data.json")
}

fn state_path(dir: &Path) -> PathBuf {
    dir.join("state.json")
}

fn load_config(dir: &Path) -> Option<AppConfig> {
    let content = fs::read_to_string(config_path(dir)).ok()?;
    serde_json::from_str(&content).ok()
}

fn save_config(dir: &Path, cfg: &AppConfig) -> Result<(), String> {
    let _ = fs::create_dir_all(dir);
    let json = serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    fs::write(config_path(dir), json).map_err(|e| e.to_string())
}

fn save_state(dir: &Path, st: &AppState) -> Result<(), String> {
    let _ = fs::create_dir_all(dir);
    let json = serde_json::to_string_pretty(st).map_err(|e| e.to_string())?;
    fs::write(state_path(dir), json).map_err(|e| e.to_string())
}

fn load_state(dir: &Path) -> AppState {
    let today = today_key();
    if let Ok(content) = fs::read_to_string(state_path(dir)) {
        if let Ok(mut st) = serde_json::from_str::<AppState>(&content) {
            if st.date != today {
                st.date = today;
                st.seconds_played = 0;
                let _ = save_state(dir, &st);
            }
            return st;
        }
    }
    let st = AppState {
        date: today,
        seconds_played: 0,
    };
    let _ = save_state(dir, &st);
    st
}

fn cleanup_missing_games(dir: &Path, cfg: &mut AppConfig) {
    let before = cfg.games.len();
    cfg.games.retain(|g| Path::new(&g.exe_path).exists());
    if cfg.games.len() != before {
        let _ = save_config(dir, cfg);
    }
}

fn get_running_processes() -> HashSet<String> {
    let mut set = HashSet::new();
    if let Ok(out) = Command::new("tasklist").args(["/FO", "CSV", "/NH"]).output() {
        let stdout = String::from_utf8_lossy(&out.stdout);
        for line in stdout.lines() {
            if let Some(stripped) = line.strip_prefix('"') {
                if let Some(end) = stripped.find('"') {
                    set.insert(stripped[..end].to_lowercase());
                }
            }
        }
    }
    set
}

fn kill_process(exe_name: &str) {
    let _ = Command::new("taskkill")
        .args(["/F", "/IM", exe_name])
        .output();
}

#[tauri::command]
fn get_status(shared: State<Arc<SharedData>>) -> StatusResponse {
    let dir = shared.data_dir.lock().unwrap().clone();
    let _guard = shared.file_lock.lock().unwrap();
    let st = load_state(&dir);

    if let Some(mut cfg) = load_config(&dir) {
        cleanup_missing_games(&dir, &mut cfg);
        StatusResponse {
            initialized: true,
            date: st.date,
            daily_limit_minutes: cfg.daily_limit_minutes,
            seconds_played: st.seconds_played,
            games: cfg.games,
        }
    } else {
        StatusResponse {
            initialized: false,
            date: st.date,
            daily_limit_minutes: 60,
            seconds_played: 0,
            games: vec![],
        }
    }
}

#[tauri::command]
fn init_app(
    daily_limit_minutes: u32,
    admin_password: String,
    shared: State<Arc<SharedData>>,
) -> Result<(), String> {
    let dir = shared.data_dir.lock().unwrap().clone();
    let _guard = shared.file_lock.lock().unwrap();
    if load_config(&dir).is_some() {
        return Err("Приложение уже инициализировано".into());
    }
    if admin_password.trim().is_empty() {
        return Err("Пароль Admin не может быть пустым".into());
    }
    let cfg = AppConfig {
        admin_password_hash: hash_password(admin_password.trim()),
        daily_limit_minutes: daily_limit_minutes.max(1),
        games: vec![],
    };
    save_config(&dir, &cfg)
}

#[tauri::command]
fn add_game(exe_path: String, shared: State<Arc<SharedData>>) -> Result<GameEntry, String> {
    let dir = shared.data_dir.lock().unwrap().clone();
    let _guard = shared.file_lock.lock().unwrap();
    let mut cfg = load_config(&dir).ok_or("Сначала настрой приложение")?;

    let clean = exe_path.trim().trim_matches('"').to_string();
    let path = Path::new(&clean);
    if !path.exists() || !clean.to_lowercase().ends_with(".exe") {
        return Err("Файл не найден или это не .exe".into());
    }

    let exe_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("Некорректное имя файла")?
        .to_string();

    if cfg
        .games
        .iter()
        .any(|g| g.exe_path.eq_ignore_ascii_case(&clean))
    {
        return Err("Эта игра уже добавлена".into());
    }

    let entry = GameEntry {
        exe_name,
        exe_path: clean,
    };
    cfg.games.push(entry.clone());
    save_config(&dir, &cfg)?;
    Ok(entry)
}

#[tauri::command]
fn set_daily_limit(
    admin_password: String,
    new_limit_minutes: u32,
    shared: State<Arc<SharedData>>,
) -> Result<(), String> {
    let dir = shared.data_dir.lock().unwrap().clone();
    let _guard = shared.file_lock.lock().unwrap();
    let mut cfg = load_config(&dir).ok_or("Сначала настрой приложение")?;

    if hash_password(admin_password.trim()) != cfg.admin_password_hash {
        return Err("Неверный пароль Admin".into());
    }
    cfg.daily_limit_minutes = new_limit_minutes.max(1);
    save_config(&dir, &cfg)
}

fn start_watcher(shared: Arc<SharedData>) {
    thread::spawn(move || loop {
        thread::sleep(Duration::from_secs(5));
        let dir = shared.data_dir.lock().unwrap().clone();
        let _guard = shared.file_lock.lock().unwrap();

        let Some(mut cfg) = load_config(&dir) else {
            continue;
        };
        cleanup_missing_games(&dir, &mut cfg);
        let mut st = load_state(&dir);

        let running = get_running_processes();
        let active: Vec<&GameEntry> = cfg
            .games
            .iter()
            .filter(|g| running.contains(&g.exe_name.to_lowercase()))
            .collect();

        if !active.is_empty() {
            let limit_sec = cfg.daily_limit_minutes * 60;
            if st.seconds_played >= limit_sec {
                for game in active {
                    kill_process(&game.exe_name);
                }
            } else {
                st.seconds_played += 5;
                let _ = save_state(&dir, &st);
                if st.seconds_played >= limit_sec {
                    for game in active {
                        kill_process(&game.exe_name);
                    }
                }
            }
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let fallback_dir = std::env::current_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("limiter_data");

    let shared = Arc::new(SharedData {
        data_dir: Mutex::new(fallback_dir),
        file_lock: Mutex::new(()),
    });

    let shared_for_setup = Arc::clone(&shared);
    let shared_for_watcher = Arc::clone(&shared);

    tauri::Builder::default()
        .setup(move |app| {
            let app_dir = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| {
                    std::env::current_dir()
                        .unwrap_or_else(|_| PathBuf::from("."))
                        .join("limiter_data")
                });
            let _ = fs::create_dir_all(&app_dir);
            *shared_for_setup.data_dir.lock().unwrap() = app_dir;
            start_watcher(shared_for_watcher);
            Ok(())
        })
        .manage(shared)
        .invoke_handler(tauri::generate_handler![
            get_status,
            init_app,
            add_game,
            set_daily_limit
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}