/// 「日常与任务」数据库的有限写入操作。
/// 注意：这些命令仅作用于任务库；项目库保持只读。
use serde_json::json;

/// 修改事项状态：PATCH /v1/pages/{page_id} properties.<状态>.select.name
pub async fn set_status(
    token: &str,
    page_id: &str,
    status_column: &str,
    status: &str,
) -> Result<(), String> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(|e| format!("HTTP 客户端初始化失败: {e}"))?;

    let url = format!("https://api.notion.com/v1/pages/{page_id}");
    let body = json!({
        "properties": {
            status_column: { "select": { "name": status } }
        }
    });
    let resp = client
        .patch(&url)
        .header("Authorization", format!("Bearer {token}"))
        .header("Notion-Version", "2022-06-28")
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("请求 Notion 失败: {e}"))?;

    let status_code = resp.status();
    if status_code.is_success() {
        Ok(())
    } else {
        let body = resp.text().await.unwrap_or_default();
        Err(match status_code.as_u16() {
            401 | 403 => "更新状态失败（401/403）：令牌缺少编辑权限".to_string(),
            404 => "更新状态失败（404）：未找到该事项页面".to_string(),
            other => format!("Notion 返回错误状态 {other}: {body}"),
        })
    }
}

/// 删除（归档）一个事项：PATCH /v1/pages/{page_id} { archived: true }
pub async fn archive_task(token: &str, page_id: &str) -> Result<(), String> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(|e| format!("HTTP 客户端初始化失败: {e}"))?;

    let url = format!("https://api.notion.com/v1/pages/{page_id}");
    let resp = client
        .patch(&url)
        .header("Authorization", format!("Bearer {token}"))
        .header("Notion-Version", "2022-06-28")
        .json(&json!({ "archived": true }))
        .send()
        .await
        .map_err(|e| format!("请求 Notion 失败: {e}"))?;

    let status = resp.status();
    if status.is_success() {
        Ok(())
    } else {
        let body = resp.text().await.unwrap_or_default();
        Err(match status.as_u16() {
            401 | 403 => "删除失败（401/403）：令牌缺少编辑权限，请确认集成对任务库可编辑".to_string(),
            404 => "删除失败（404）：未找到该事项页面".to_string(),
            other => format!("Notion 返回错误状态 {other}: {body}"),
        })
    }
}
