use crate::task_model::{Task, TaskFieldMap};
use serde_json::Value;

/// 只读查询「日常与任务」数据库，解析为事项列表。
/// 仅发送 POST .../query（读取语义），不含任何写入请求。
pub async fn query_tasks(
    token: &str,
    database_id: &str,
    fields: &TaskFieldMap,
) -> Result<Vec<Task>, String> {
    // 空列名回退默认值，兼容旧配置
    let defaults = TaskFieldMap::default();
    let fill = |configured: &str, default: &str| {
        if configured.trim().is_empty() {
            default.to_string()
        } else {
            configured.to_string()
        }
    };
    let fields = TaskFieldMap {
        name: fill(&fields.name, &defaults.name),
        status: fill(&fields.status, &defaults.status),
        assignee: fill(&fields.assignee, &defaults.assignee),
        kind: fill(&fields.kind, &defaults.kind),
        area: fill(&fields.area, &defaults.area),
        date: fill(&fields.date, &defaults.date),
        project: fill(&fields.project, &defaults.project),
        result: fill(&fields.result, &defaults.result),
        need_sync: fill(&fields.need_sync, &defaults.need_sync),
        source: fill(&fields.source, &defaults.source),
    };
    let fields = &fields;

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(|e| format!("HTTP 客户端初始化失败: {e}"))?;

    let url = format!("https://api.notion.com/v1/databases/{database_id}/query");
    let resp = client
        .post(&url)
        .header("Authorization", format!("Bearer {token}"))
        .header("Notion-Version", "2022-06-28")
        .header("Content-Type", "application/json")
        .json(&serde_json::json!({ "page_size": 100 }))
        .send()
        .await
        .map_err(|e| format!("请求 Notion 失败（网络或超时）: {e}"))?;

    let status = resp.status();
    if !status.is_success() {
        let body = resp.text().await.unwrap_or_default();
        return Err(match status.as_u16() {
            401 | 403 => "Notion 拒绝访问任务库（401/403）：请检查令牌与数据库共享".to_string(),
            404 => "未找到任务库（404）：请检查数据库 ID 与共享".to_string(),
            other => format!("Notion 返回错误状态 {other}: {body}"),
        });
    }

    let raw: Value = resp
        .json()
        .await
        .map_err(|e| format!("解析 Notion 响应失败: {e}"))?;

    let mut tasks = Vec::new();
    let Some(results) = raw.get("results").and_then(|r| r.as_array()) else {
        return Ok(tasks);
    };

    for page in results {
        let id = page
            .get("id")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string();
        let page_url = page
            .get("url")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string();

        let props = page
            .get("properties")
            .cloned()
            .unwrap_or_else(|| serde_json::json!({}));

        let prop = |key: &str| {
            if key.is_empty() {
                None
            } else {
                props.get(key).cloned()
            }
        };

        let name = prop(&fields.name)
            .and_then(|p| {
                p.get("title")
                    .and_then(|t| t.as_array())
                    .and_then(|arr| arr.first())
                    .and_then(|x| x.get("plain_text"))
                    .and_then(|s| s.as_str())
                    .map(|s| s.to_string())
            })
            .unwrap_or_else(|| "<未命名>".to_string());

        let status = prop(&fields.status)
            .map(|p| select_status_name(&p))
            .unwrap_or_default();
        let assignee = prop(&fields.assignee)
            .and_then(|p| p.get("select").cloned())
            .and_then(|s| s.get("name").and_then(|n| n.as_str()).map(String::from))
            .unwrap_or_default();
        let kind = prop(&fields.kind)
            .and_then(|p| p.get("select").cloned())
            .and_then(|s| s.get("name").and_then(|n| n.as_str()).map(String::from))
            .unwrap_or_default();
        let area = prop(&fields.area)
            .and_then(|p| p.get("select").cloned())
            .and_then(|s| s.get("name").and_then(|n| n.as_str()).map(String::from))
            .unwrap_or_default();

        let (date, has_time) = prop(&fields.date)
            .and_then(|p| p.get("date").cloned())
            .map(|d| {
                let start = d
                    .get("start")
                    .and_then(|s| s.as_str())
                    .unwrap_or_default()
                    .to_string();
                let has_time = d.get("is_datetime").and_then(|b| b.as_bool()).unwrap_or(false);
                (start, has_time)
            })
            .unwrap_or_default();

        let project_ids = prop(&fields.project)
            .and_then(|p| p.get("relation").and_then(|r| r.as_array()).cloned())
            .map(|arr| {
                arr.iter()
                    .filter_map(|r| r.get("id").and_then(|i| i.as_str()).map(String::from))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();

        let result = prop(&fields.result)
            .map(|p| rich_text(&p))
            .unwrap_or_default();

        let need_sync = prop(&fields.need_sync)
            .and_then(|p| p.get("checkbox").cloned())
            .and_then(|b| b.as_bool())
            .unwrap_or(false);

        let source = prop(&fields.source)
            .and_then(|p| p.get("select").cloned())
            .and_then(|s| s.get("name").and_then(|n| n.as_str()).map(String::from))
            .unwrap_or_default();

        tasks.push(Task {
            id,
            name,
            status,
            assignee,
            kind,
            area,
            date,
            has_time,
            project_ids,
            result,
            need_sync,
            source,
            page_url,
        });
    }

    Ok(tasks)
}

fn rich_text(p: &Value) -> String {
    p.get("rich_text")
        .and_then(|r| r.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.get("plain_text").and_then(|s| s.as_str()))
                .collect::<Vec<_>>()
                .join("")
        })
        .unwrap_or_default()
}

fn select_status_name(p: &Value) -> String {
    if let Some(n) = p.get("status").and_then(|s| s.get("name")).and_then(|n| n.as_str()) {
        return n.to_string();
    }
    p.get("select")
        .and_then(|s| s.get("name"))
        .and_then(|n| n.as_str())
        .unwrap_or_default()
        .to_string()
}
