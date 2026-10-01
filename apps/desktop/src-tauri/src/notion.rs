use crate::model::{FieldMap, Project};
use serde_json::Value;

/// 容忍用户粘贴各种形态：32 位 hex、带连字符 UUID、或整条 Notion URL。
/// 把非十六进制字符当作分隔符，取第一个连续 32 位十六进制串。
pub fn normalize_database_id(input: &str) -> String {
    let raw: String = input
        .chars()
        .map(|c| if c.is_ascii_hexdigit() { c } else { ' ' })
        .collect();
    raw.split_whitespace()
        .find(|s| s.len() == 32)
        .unwrap_or("")
        .to_string()
}

/// 调用只读的 database query，解析为项目卡片列表。
/// 该函数只发送 POST .../query，不包含任何写入请求。
pub async fn query_projects(token: &str, database_id: &str, fields: &FieldMap) -> Result<Vec<Project>, String> {
    // 旧配置里新增字段可能被存成空字符串，空值回退到内置默认列名
    let defaults = FieldMap::default();
    let fill = |configured: &str, default: &str| {
        if configured.trim().is_empty() {
            default.to_string()
        } else {
            configured.to_string()
        }
    };
    let fields = FieldMap {
        name: fill(&fields.name, &defaults.name),
        status: fill(&fields.status, &defaults.status),
        stage: fill(&fields.stage, &defaults.stage),
        next_step: fill(&fields.next_step, &defaults.next_step),
        decision: fill(&fields.decision, &defaults.decision),
        updated_at: fill(&fields.updated_at, &defaults.updated_at),
        home_url: fill(&fields.home_url, &defaults.home_url),
        doc_url: fill(&fields.doc_url, &defaults.doc_url),
        discuss_url: fill(&fields.discuss_url, &defaults.discuss_url),
        visible: fields.visible.clone(),
        priority: fields.priority.clone(),
        tags: fill(&fields.tags, &defaults.tags),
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
            401 | 403 => "Notion 拒绝访问（401/403）：请检查只读 token 是否正确，并确认已把集成共享给该数据库".to_string(),
            404 => "未找到数据库（404）：请检查数据库 ID，并确认集成已被添加到该数据库的共享中".to_string(),
            other => format!("Notion 返回错误状态 {other}: {body}"),
        });
    }

    let raw: Value = resp
        .json()
        .await
        .map_err(|e| format!("解析 Notion 响应失败: {e}"))?;

    let mut projects = Vec::new();
    let Some(results) = raw.get("results").and_then(|r| r.as_array()) else {
        return Ok(projects);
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
        let page_edited = page
            .get("last_edited_time")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string();

        let props = page.get("properties").cloned().unwrap_or_else(|| serde_json::json!({}));

        let prop = |key: &str| {
            if key.is_empty() {
                None
            } else {
                props.get(key).cloned()
            }
        };

        // Desktop Visible：未勾选则跳过
        if let Some(v) = prop(&fields.visible) {
            if v.get("checkbox").and_then(|b| b.as_bool()) == Some(false) {
                continue;
            }
        }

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
            .map(|p| status_name(&p))
            .unwrap_or_default();

        let stage = prop(&fields.stage).map(|p| rich_text(&p)).unwrap_or_default();
        let next_step = prop(&fields.next_step).map(|p| rich_text(&p)).unwrap_or_default();
        let decision = prop(&fields.decision).map(|p| rich_text(&p)).unwrap_or_default();

        let mut updated = prop(&fields.updated_at)
            .map(|p| match p.get("last_edited_time").and_then(|v| v.as_str()) {
                Some(t) => t.to_string(),
                None => rich_text(&p),
            })
            .filter(|s| !s.is_empty())
            .unwrap_or(page_edited);
        if updated.len() >= 10 {
            updated = updated[..10].to_string();
        }

        let home_url = prop(&fields.home_url)
            .and_then(|p| p.get("url").and_then(|u| u.as_str()).map(String::from))
            .filter(|s| !s.is_empty())
            .unwrap_or(page_url.clone());
        let doc_url = url_prop(&prop(&fields.doc_url));
        let discuss_url = url_prop(&prop(&fields.discuss_url));

        let mut tags = Vec::new();
        if let Some(p) = prop(&fields.tags) {
            if let Some(opts) = p.get("multi_select").and_then(|m| m.as_array()) {
                for o in opts {
                    if let Some(n) = o.get("name").and_then(|n| n.as_str()) {
                        tags.push(n.to_string());
                    }
                }
            } else if let Some(n) = p.get("select").and_then(|s| s.get("name")).and_then(|n| n.as_str()) {
                tags.push(n.to_string());
            }
        }

        let priority = prop(&fields.priority)
            .and_then(|p| p.get("number").and_then(|n| n.as_f64()));

        projects.push(Project {
            id,
            name,
            status,
            stage,
            next_step,
            decision,
            updated_at: updated,
            home_url: home_url,
            doc_url,
            discuss_url,
            tags,
            priority,
        });
    }

    // Priority 升序优先，其余按更新时间降序
    projects.sort_by(|a, b| match (a.priority, b.priority) {
        (Some(x), Some(y)) => x.partial_cmp(&y).unwrap_or(std::cmp::Ordering::Equal),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => b.updated_at.cmp(&a.updated_at),
    });

    Ok(projects)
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

fn status_name(p: &Value) -> String {
    if let Some(n) = p.get("status").and_then(|s| s.get("name")).and_then(|n| n.as_str()) {
        return n.to_string();
    }
    p.get("select")
        .and_then(|s| s.get("name"))
        .and_then(|n| n.as_str())
        .unwrap_or_default()
        .to_string()
}

fn url_prop(v: &Option<Value>) -> String {
    v.as_ref()
        .and_then(|p| p.get("url"))
        .and_then(|u| u.as_str())
        .unwrap_or_default()
        .to_string()
}
