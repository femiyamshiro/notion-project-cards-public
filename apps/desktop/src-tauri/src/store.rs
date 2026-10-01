use crate::model::{CacheFile, Settings};
use crate::task_model::TaskCacheFile;
use std::fs;
use std::path::PathBuf;

/// 数据目录：配置、缓存、凭据。
const DATA_DIR: &str = "NotionProjectCards";
const SETTINGS_FILE: &str = "settings.json";
const CACHE_FILE: &str = "cache.json";
const TASK_CACHE_FILE: &str = "task-cache.json";
const CRED_SERVICE: &str = "notion-project-cards";
const CRED_USER: &str = "notion-read-token";

fn data_dir() -> Result<PathBuf, String> {
    let base = dirs_appdata()?;
    let dir = base.join(DATA_DIR);
    fs::create_dir_all(&dir).map_err(|e| format!("创建数据目录失败: {e}"))?;
    Ok(dir)
}

#[cfg(windows)]
fn dirs_appdata() -> Result<PathBuf, String> {
    std::env::var("APPDATA")
        .map(PathBuf::from)
        .map_err(|_| "未找到 APPDATA 目录".to_string())
}

#[cfg(not(windows))]
fn dirs_appdata() -> Result<PathBuf, String> {
    std::env::var("HOME")
        .map(|h| PathBuf::from(h).join(".config"))
        .map_err(|_| "未找到 HOME 目录".to_string())
}

// ---- 设置 ----

pub fn load_settings() -> Settings {
    let Ok(dir) = data_dir() else {
        return Settings::default();
    };
    let path = dir.join(SETTINGS_FILE);
    match fs::read_to_string(&path) {
        Ok(content) => serde_json::from_str(&content).unwrap_or_default(),
        Err(_) => Settings::default(),
    }
}

pub fn save_settings(settings: &Settings) -> Result<(), String> {
    let dir = data_dir()?;
    let path = dir.join(SETTINGS_FILE);
    let content = serde_json::to_string_pretty(settings)
        .map_err(|e| format!("序列化设置失败: {e}"))?;
    fs::write(path, content).map_err(|e| format!("写入设置失败: {e}"))
}

// ---- 缓存 ----

pub fn load_cache() -> Option<CacheFile> {
    let dir = data_dir().ok()?;
    let path = dir.join(CACHE_FILE);
    let content = fs::read_to_string(path).ok()?;
    serde_json::from_str(&content).ok()
}

pub fn save_cache(cache: &CacheFile) {
    if let Ok(dir) = data_dir() {
        let path = dir.join(CACHE_FILE);
        if let Ok(content) = serde_json::to_string(cache) {
            let _ = fs::write(path, content);
        }
    }
}

// ---- 任务缓存 ----

pub fn load_task_cache() -> Option<TaskCacheFile> {
    let dir = data_dir().ok()?;
    let path = dir.join(TASK_CACHE_FILE);
    let content = fs::read_to_string(path).ok()?;
    serde_json::from_str(&content).ok()
}

pub fn save_task_cache(cache: &TaskCacheFile) {
    if let Ok(dir) = data_dir() {
        let path = dir.join(TASK_CACHE_FILE);
        if let Ok(content) = serde_json::to_string(cache) {
            let _ = fs::write(path, content);
        }
    }
}

// ---- Token（Windows 凭据管理器）----

fn credential() -> Result<keyring::Entry, String> {
    keyring::Entry::new(CRED_SERVICE, CRED_USER).map_err(|e| format!("凭据初始化失败: {e}"))
}

pub fn load_token() -> Option<String> {
    credential().ok()?.get_password().ok()
}

pub fn save_token(token: &str) -> Result<(), String> {
    if token.trim().is_empty() {
        return clear_token();
    }
    credential()?
        .set_password(token.trim())
        .map_err(|e| format!("写入凭据管理器失败: {e}"))
}

pub fn clear_token() -> Result<(), String> {
    credential()?.delete_credential().map_err(|e| format!("清除凭据失败: {e}"))
}

pub fn has_token() -> bool {
    load_token().is_some()
}

/// 数据目录路径（供设置界面展示）
pub fn data_dir_display() -> String {
    data_dir()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default()
}
