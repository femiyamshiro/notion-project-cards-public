use serde::{Deserialize, Serialize};

/// 「日常与任务」数据库的列名映射。留空表示该数据库没有这一列。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TaskFieldMap {
    /// 事项标题（title）
    pub name: String,
    /// 状态（status 或 select）
    pub status: String,
    /// 执行者（select）
    pub assignee: String,
    /// 类型（select）
    pub kind: String,
    /// 领域（select）
    pub area: String,
    /// 日期（date）
    pub date: String,
    /// 关联项目（relation）
    pub project: String,
    /// 结果（rich text）
    pub result: String,
    /// 需同步项目（checkbox）
    pub need_sync: String,
    /// 来源（select）
    pub source: String,
}

impl Default for TaskFieldMap {
    fn default() -> Self {
        Self {
            name: "事项".to_string(),
            status: "状态".to_string(),
            assignee: "执行者".to_string(),
            kind: "类型".to_string(),
            area: "领域".to_string(),
            date: "日期".to_string(),
            project: "关联项目".to_string(),
            result: "结果".to_string(),
            need_sync: "需同步项目".to_string(),
            source: "来源".to_string(),
        }
    }
}

/// 一个日常事项卡片所需的最小数据
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    pub id: String,
    pub name: String,
    pub status: String,
    pub assignee: String,
    pub kind: String,
    pub area: String,
    /// ISO 日期/日期时间字符串；空表示未安排日期
    pub date: String,
    /// 是否带有时间（date 类型 is_datetime）
    pub has_time: bool,
    /// 关联项目（relation 页面 id 列表）
    pub project_ids: Vec<String>,
    pub result: String,
    pub need_sync: bool,
    pub source: String,
    /// 事项对应的 Notion 页面 URL
    pub page_url: String,
}

/// 任务库读取结果
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskFetchResult {
    /// live / cache / mock / error
    pub source: String,
    pub updated_at: String,
    pub tasks: Vec<Task>,
    pub offline: bool,
    pub error: String,
}

/// 任务本地缓存
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskCacheFile {
    pub saved_at: String,
    pub tasks: Vec<Task>,
}
