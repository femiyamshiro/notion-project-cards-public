use serde::{Deserialize, Serialize};

/// Notion 数据库列名 → 卡片字段的映射。留空表示该数据库没有这一列。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct FieldMap {
    /// 标题列（title）
    pub name: String,
    /// 状态列（status 或 select）
    pub status: String,
    /// 当前阶段（rich text）
    pub stage: String,
    /// 下一步（rich text）
    pub next_step: String,
    /// 最近决策（rich text，可选）
    pub decision: String,
    /// 最近更新（last_edited_time；留空时使用页面系统更新时间）
    pub updated_at: String,
    /// 项目主页（url）
    pub home_url: String,
    /// 当前设计文档（url）
    pub doc_url: String,
    /// 讨论 / 决策记录（url）
    pub discuss_url: String,
    /// 是否在桌面显示（checkbox）
    pub visible: String,
    /// 排序权重（number，升序）
    pub priority: String,
    /// 领域 / 标签（select 或 multi_select）
    pub tags: String,
}

impl Default for FieldMap {
    fn default() -> Self {
        Self {
            name: "项目".to_string(),
            status: "状态".to_string(),
            stage: "当前阶段".to_string(),
            next_step: "下一步".to_string(),
            decision: String::new(),
            updated_at: "最近更新".to_string(),
            home_url: "项目主页".to_string(),
            doc_url: "当前文档".to_string(),
            discuss_url: "最近讨论".to_string(),
            visible: String::new(),
            priority: String::new(),
            tags: "领域".to_string(),
        }
    }
}

/// 非敏感设置，存放在 %APPDATA% 下的 settings.json
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub database_id: String,
    pub refresh_minutes: u64,
    /// 演示模式：不访问网络，使用内置示例数据
    pub demo_mode: bool,
    /// 布局：dashboard（横向网格）或 list（竖向单列）
    pub layout: String,
    /// 本地卡片排序：按项目页面 ID 排列；未列出的新项目追加到末尾
    #[serde(default)]
    pub order: Vec<String>,
    /// 是否在面板显示已完成项目，默认隐藏
    #[serde(default)]
    pub show_done: bool,
    /// 窗口锁定：锁定后不可拖动、不可缩放
    #[serde(default)]
    pub window_locked: bool,
    /// 「日常与任务」数据库 ID
    #[serde(default = "default_task_database")]
    pub task_database_id: String,
    pub fields: FieldMap,
    /// 「日常与任务」列名映射
    #[serde(default)]
    pub task_fields: crate::task_model::TaskFieldMap,
}

fn default_task_database() -> String {
    String::new().to_string()
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            database_id: String::new(),
            refresh_minutes: 5,
            demo_mode: false,
            layout: "dashboard".to_string(),
            order: Vec::new(),
            show_done: false,
            window_locked: false,
            task_database_id: default_task_database(),
            fields: FieldMap::default(),
            task_fields: crate::task_model::TaskFieldMap::default(),
        }
    }
}

/// 一个项目卡片所需的最小数据
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub id: String,
    pub name: String,
    pub status: String,
    pub stage: String,
    pub next_step: String,
    #[serde(default)]
    pub decision: String,
    pub updated_at: String,
    pub home_url: String,
    pub doc_url: String,
    pub discuss_url: String,
    pub tags: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub priority: Option<f64>,
}

/// 本地缓存文件：只保存桌面展示所需字段
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheFile {
    pub saved_at: String,
    pub projects: Vec<Project>,
}

/// 返回给前端的一次读取结果
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FetchResult {
    /// live / cache / mock / error
    pub source: String,
    /// 本次数据的产生时间（本地时钟，HH:MM:SS）
    pub updated_at: String,
    pub projects: Vec<Project>,
    pub offline: bool,
    pub error: String,
}
