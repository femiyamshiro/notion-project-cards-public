use std::process::Command;

/// 探测本机是否注册了 notion:// 协议（即是否安装 Notion 桌面端）。
fn notion_app_installed() -> bool {
    Command::new("reg")
        .args(["query", r"HKCR\notion\shell\open\command"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// 把 https://www.notion.so/... 转成 notion:// 深链，交由桌面端打开。
fn to_app_url(url: &str) -> String {
    if url.starts_with("notion://") {
        return url.to_string();
    }
    url.replacen("https://", "notion://", 1)
        .replacen("http://", "notion://", 1)
}

/// 打开 Notion 链接：优先桌面 App；未安装或调用失败则回退网页版。
/// 任何情况下都不因客户端缺失而中断程序。
pub fn open(url: &str, prefer_app: bool) -> Result<(), String> {
    if url.is_empty() {
        return Ok(());
    }

    let target = if prefer_app && notion_app_installed() {
        to_app_url(url)
    } else {
        url.to_string()
    };

    let spawned = Command::new("cmd")
        .args(["/C", "start", "", &target])
        .spawn();

    match spawned {
        Ok(_) => Ok(()),
        Err(_) if prefer_app && target != url => {
            // 深链启动失败时最后再尝试普通网页链接
            Command::new("cmd")
                .args(["/C", "start", "", url])
                .spawn()
                .map_err(|e| format!("打开链接失败: {e}"))?;
            Ok(())
        }
        Err(e) => Err(format!("打开链接失败: {e}")),
    }
}
