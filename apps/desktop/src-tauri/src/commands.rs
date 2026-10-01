use crate::links;
use crate::mock;
use crate::model::{CacheFile, FetchResult, Settings};
use crate::notion;
use crate::store;
use crate::task_model::{TaskCacheFile, TaskFetchResult};
use crate::task_query;
use crate::task_write;
use chrono::Local;
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager,
};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};

fn now_time() -> String {
    Local::now().format("%H:%M:%S").to_string()
}

/// 判断项目是否处于“已完成/归档”状态
fn is_done_status(s: &str) -> bool {
    let t = s.trim().to_lowercase();
    t.contains("完成") || t == "done" || t.contains("archived") || t.contains("归档")
}

/// 供前端读取的安全设置（不含 token）
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicSettings {
    database_id: String,
    refresh_minutes: u64,
    demo_mode: bool,
    show_done: bool,
    window_locked: bool,
    fields: crate::model::FieldMap,
    has_token: bool,
    data_dir: String,
    auto_start: bool,
}

#[tauri::command]
fn get_settings(app: AppHandle) -> PublicSettings {
    let s = store::load_settings();
    let auto_start = app.autolaunch().is_enabled().unwrap_or(false);
    PublicSettings {
        database_id: s.database_id,
        refresh_minutes: s.refresh_minutes,
        demo_mode: s.demo_mode,
        show_done: s.show_done,
        window_locked: s.window_locked,
        fields: s.fields,
        has_token: store::has_token(),
        data_dir: store::data_dir_display(),
        auto_start,
    }
}

/// 切换横/竖布局：持久化并调整窗口尺寸，同时把窗口夹回当前显示器内。
/// 保存本地卡片拖拽顺序（项目页面 ID 列表）。不写 Notion。
#[tauri::command]
fn set_project_order(order: Vec<String>) -> Result<(), String> {
    let mut s = store::load_settings();
    s.order = order;
    store::save_settings(&s)
}

#[tauri::command]
fn save_settings(settings: Settings) -> Result<(), String> {
    let existing = store::load_settings();
    let mut to_save = settings;
    // 容忍粘贴 URL / UUID，统一规整为 32 位数据库 ID
    to_save.database_id = notion::normalize_database_id(&to_save.database_id);
    // 布局字段已废弃，保留已有值以避免修改用户设置文件
    to_save.layout = existing.layout;
    if to_save.refresh_minutes == 0 {
        to_save.refresh_minutes = 5;
    }
    if to_save.refresh_minutes > 1440 {
        to_save.refresh_minutes = 1440;
    }
    store::save_settings(&to_save)
}

#[tauri::command]
fn save_token(token: String) -> Result<(), String> {
    store::save_token(&token)
}

#[tauri::command]
fn clear_token() -> Result<(), String> {
    store::clear_token()
}

/// 读取项目数据。
/// - 演示模式 / 未配置：返回内置示例
/// - 正常：请求 Notion，成功后写缓存；失败时返回缓存并标记离线
#[tauri::command]
async fn refresh_projects(app: AppHandle) -> Result<FetchResult, String> {
    let settings = store::load_settings();

    // 演示模式
    if settings.demo_mode {
        return Ok(FetchResult {
            source: "mock".into(),
            updated_at: now_time(),
            projects: mock::demo_projects(),
            offline: false,
            error: String::new(),
        });
    }

    // 未配置 token 或数据库
    let Some(token) = store::load_token() else {
        return Ok(FetchResult {
            source: "mock".into(),
            updated_at: now_time(),
            projects: mock::demo_projects(),
            offline: true,
            error: "尚未配置 Notion 只读令牌，当前显示示例数据".into(),
        });
    };
    if settings.database_id.trim().is_empty() {
        return Ok(FetchResult {
            source: "mock".into(),
            updated_at: now_time(),
            projects: mock::demo_projects(),
            offline: true,
            error: "尚未配置数据库 ID，当前显示示例数据".into(),
        });
    }

    let db_id = notion::normalize_database_id(&settings.database_id);
    match notion::query_projects(&token, &db_id, &settings.fields).await {
        Ok(mut projects) => {
            // 默认隐藏“已完成”历史项目，可在设置中开启显示
            if !settings.show_done {
                projects.retain(|p| !is_done_status(&p.status));
            }
            // 应用本地拖拽排序：按 settings.order 中的 ID 顺序，未列出的新项目保持相对顺序追加
            let order = &settings.order;
            let rank = |id: &str| -> i64 {
                order
                    .iter()
                    .position(|x| x == id)
                    .map(|i| i as i64)
                    .unwrap_or(i64::MAX)
            };
            // slice::sort_by 是稳定排序，未排序的新项目保留 Notion 返回的相对顺序
            projects.sort_by(|a, b| rank(&a.id).cmp(&rank(&b.id)));
            let saved_at = now_time();
            store::save_cache(&CacheFile {
                saved_at: saved_at.clone(),
                projects: projects.clone(),
            });
            Ok(FetchResult {
                source: "live".into(),
                updated_at: saved_at,
                projects,
                offline: false,
                error: String::new(),
            })
        }
        Err(err) => {
            // 失败：保留最近一次成功数据
            if let Some(cache) = store::load_cache() {
                let mut projects = cache.projects;
                if !settings.show_done {
                    projects.retain(|p| !is_done_status(&p.status));
                }
                let result = FetchResult {
                    source: "cache".into(),
                    updated_at: cache.saved_at,
                    projects,
                    offline: true,
                    error: format!("读取失败，显示上次缓存：{err}"),
                };
                let _ = app.emit("projects-error", &result.error);
                Ok(result)
            } else {
                let result = FetchResult {
                    source: "error".into(),
                    updated_at: now_time(),
                    projects: Vec::new(),
                    offline: true,
                    error: err,
                };
                let _ = app.emit("projects-error", &result.error);
                Ok(result)
            }
        }
    }
}

/// 读取「日常与任务」数据。
/// - 演示模式：返回内置示例任务
/// - 正常：请求任务库，成功后写缓存；失败返回任务缓存
#[tauri::command]
async fn refresh_tasks(app: AppHandle) -> Result<TaskFetchResult, String> {
    let settings = store::load_settings();

    if settings.demo_mode {
        return Ok(TaskFetchResult {
            source: "mock".into(),
            updated_at: now_time(),
            tasks: mock::demo_tasks(),
            offline: false,
            error: String::new(),
        });
    }

    let Some(token) = store::load_token() else {
        return Ok(TaskFetchResult {
            source: "mock".into(),
            updated_at: now_time(),
            tasks: mock::demo_tasks(),
            offline: true,
            error: "尚未配置 Notion 只读令牌，当前显示示例事项".into(),
        });
    };
    if settings.task_database_id.trim().is_empty() {
        return Ok(TaskFetchResult {
            source: "mock".into(),
            updated_at: now_time(),
            tasks: mock::demo_tasks(),
            offline: true,
            error: "尚未配置任务库 ID".into(),
        });
    }

    let db_id = crate::notion::normalize_database_id(&settings.task_database_id);
    match task_query::query_tasks(&token, &db_id, &settings.task_fields).await {
        Ok(tasks) => {
            let saved_at = now_time();
            store::save_task_cache(&TaskCacheFile {
                saved_at: saved_at.clone(),
                tasks: tasks.clone(),
            });
            Ok(TaskFetchResult {
                source: "live".into(),
                updated_at: saved_at,
                tasks,
                offline: false,
                error: String::new(),
            })
        }
        Err(err) => {
            if let Some(cache) = store::load_task_cache() {
                let result = TaskFetchResult {
                    source: "cache".into(),
                    updated_at: cache.saved_at,
                    tasks: cache.tasks,
                    offline: true,
                    error: format!("读取失败，显示上次缓存：{err}"),
                };
                let _ = app.emit("tasks-error", &result.error);
                Ok(result)
            } else {
                let result = TaskFetchResult {
                    source: "error".into(),
                    updated_at: now_time(),
                    tasks: Vec::new(),
                    offline: true,
                    error: err,
                };
                let _ = app.emit("tasks-error", &result.error);
                Ok(result)
            }
        }
    }
}

/// 修改日常事项状态（勾选完成/还原）。仅作用于任务库。
#[tauri::command]
async fn set_task_status(task_id: String, status: String) -> Result<(), String> {
    let token = store::load_token()
        .ok_or_else(|| "未配置 Notion 令牌，无法更新状态".to_string())?;
    let settings = store::load_settings();
    let status_column = if settings.task_fields.status.trim().is_empty() {
        "状态".to_string()
    } else {
        settings.task_fields.status
    };
    task_write::set_status(&token, &task_id, &status_column, &status).await
}

/// 删除（归档）一个日常事项。仅作用于任务库。
#[tauri::command]
async fn delete_task(task_id: String) -> Result<(), String> {
    let token = store::load_token()
        .ok_or_else(|| "未配置 Notion 令牌，无法删除".to_string())?;
    task_write::archive_task(&token, &task_id).await
}

#[tauri::command]
fn open_project_link(url: String) -> Result<(), String> {
    links::open(&url, true)
}

#[tauri::command]
fn set_auto_start(app: AppHandle, enabled: bool) -> Result<(), String> {
    let manager = app.autolaunch();
    if enabled {
        if !manager.is_enabled().unwrap_or(false) {
            manager.enable().map_err(|e| format!("设置开机启动失败: {e}"))?;
        }
    } else if manager.is_enabled().unwrap_or(false) {
        manager.disable().map_err(|e| format!("取消开机启动失败: {e}"))?;
    }
    Ok(())
}

#[tauri::command]
fn toggle_always_on_top(app: AppHandle) -> Result<bool, String> {
    let win = app
        .get_webview_window("main")
        .ok_or_else(|| "未找到主窗口".to_string())?;
    let next = !win.is_always_on_top().unwrap_or(false);
    win.set_always_on_top(next)
        .map_err(|e| format!("切换置顶失败: {e}"))?;
    Ok(next)
}

/// 锁定/解锁窗口：锁定后禁止调整大小；是否可拖动由前端根据锁定状态关闭拖拽区。
/// 锁定状态持久化，重启后保持。
#[tauri::command]
fn set_window_locked(app: AppHandle, locked: bool) -> Result<bool, String> {
    let mut s = store::load_settings();
    s.window_locked = locked;
    store::save_settings(&s)?;
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.set_resizable(!locked);
    }
    Ok(locked)
}

/// 从剪贴板读取并保存只读令牌（仅接受 ntn_/secret_ 开头），返回是否成功。
#[tauri::command]
fn save_token_from_clipboard() -> Result<bool, String> {
    let text = arboard::Clipboard::new()
        .and_then(|mut c| c.get_text())
        .map_err(|e| format!("读取剪贴板失败: {e}"))?
        .trim()
        .to_string();
    if text.starts_with("ntn_") || text.starts_with("secret_") {
        store::save_token(&text)?;
        Ok(true)
    } else {
        Ok(false)
    }
}

#[tauri::command]
fn hide_to_tray(app: AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.hide();
    }
}

fn show_main_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
    }
}

#[tauri::command]
fn quit_app(app: AppHandle) {
    app.exit(0);
}

/// 创建托盘图标与右键菜单（左键切换显示/隐藏）。
fn build_tray(app: &tauri::AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let show_item = MenuItem::with_id(app, "show", "显示面板", true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show_item, &quit_item])?;

    TrayIconBuilder::with_id("main-tray")
        .icon(app.default_window_icon().ok_or("缺少默认窗口图标")?.clone())
        .tooltip("Notion 项目面板")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => show_main_window(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle();
                if let Some(win) = app.get_webview_window("main") {
                    if win.is_visible().unwrap_or(false) {
                        let _ = win.hide();
                    } else {
                        show_main_window(app);
                    }
                }
            }
        })
        .build(app)?;
    Ok(())
}

/// 应用命令注册。
pub fn build(builder: tauri::Builder<tauri::Wry>) -> tauri::Builder<tauri::Wry> {
    builder
        // 单实例必须最先注册：重复启动时聚焦已有窗口，避免开机项等造成双开
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.show();
                let _ = win.unminimize();
                let _ = win.set_focus();
            }
        }))
        .setup(|app| {
            build_tray(app.handle())?;
            if let Some(win) = app.get_webview_window("main") {
                let initial_settings = store::load_settings();
                // 恢复窗口锁定状态（不可缩放）
                let _ = win.set_resizable(!initial_settings.window_locked);
                // 窗口位置/尺寸默认由 window-state 插件恢复（含上次所在位置）。
                // 仅当没有任何已保存状态（首次运行）时，按布局给一个默认尺寸。
                let state_file = std::env::var("APPDATA")
                    .ok()
                    .map(|d| {
                        std::path::Path::new(&d)
                            .join("com.fenok.notion-cards")
                            .join(".window-state.json")
                    })
                    .filter(|p| p.exists());
                if state_file.is_none() {
                    let _ = win.set_size(tauri::LogicalSize::new(620.0, 380.0));
                }

                // 恢复后若窗口落在任何屏幕之外（如副屏已拔），回主屏；
                // 位置正常时不干预，保证下次启动还在原位。
                let monitors = win.available_monitors().unwrap_or_default();
                if let (Ok(pos), Ok(size)) = (win.outer_position(), win.outer_size()) {
                    let (x, y) = (pos.x, pos.y);
                    let (w, h) = (size.width as i32, size.height as i32);
                    let on_screen = monitors.iter().any(|m| {
                        let (mx, my) = (m.position().x, m.position().y);
                        let (mw, mh) = (m.size().width as i32, m.size().height as i32);
                        let overlap_x = (x + w).min(mx + mw) - x.max(mx);
                        let overlap_y = (y + h).min(my + mh) - y.max(my);
                        overlap_x > 120 && overlap_y > 40
                    });
                    if !on_screen {
                        if let Ok(Some(primary)) = win.primary_monitor() {
                            let pp = primary.position();
                            let ps = primary.size();
                            let nx = pp.x + (ps.width as i32 - size.width as i32) / 2;
                            let ny = pp.y + (ps.height as i32 - size.height as i32) / 3;
                            let _ = win.set_position(tauri::PhysicalPosition::new(
                                nx.max(pp.x),
                                ny.max(pp.y),
                            ));
                        }
                    }
                }
            }
            Ok(())
        })
        .plugin(
            // 持久化并恢复窗口位置与尺寸；忽略可见性，避免托盘隐藏状态被记住
            tauri_plugin_window_state::Builder::default()
                .with_state_flags(
                    tauri_plugin_window_state::StateFlags::all()
                        & !tauri_plugin_window_state::StateFlags::VISIBLE,
                )
                .build(),
        )
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            None,
        ))
        .invoke_handler(tauri::generate_handler![
            get_settings,
            save_settings,
            set_project_order,
            save_token,
            save_token_from_clipboard,
            clear_token,
            refresh_projects,
            refresh_tasks,
            set_task_status,
            delete_task,
            open_project_link,
            set_auto_start,
            toggle_always_on_top,
            set_window_locked,
            hide_to_tray,
            quit_app
        ])
}
