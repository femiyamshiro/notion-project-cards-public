# Notion 项目面板（notion-project-cards）

Tauri 2 Windows 桌面面板：项目卡片 + 日常任务。顶栏「项目」「日常」胶囊切换视图（紧邻置顶按钮）；竖版布局已移除。

- 技术栈：**Tauri 2**（Rust 后端 + 原生 HTML/CSS/JS 前端，无打包框架）+ WebView2
- 形态：无边框半透明窗口 + 系统托盘，不占任务栏，可开机自启
- 版本：0.1.0（源码快照，未发布预构建安装包）

---

## 功能

### 项目视图
- 卡片显示：状态（彩色圆点）、阶段、下一步、链接（打开项目 / 当前文档 / 最近讨论）
- 本地拖拽排序（不写 Notion，不跨设备同步）
- 置顶、锁定窗口（防误拖动/缩放）、托盘最小化、手动/自动刷新（默认 5 分钟，可设 1–1440）
- 项目查询为**只读**：仅 `POST /v1/databases/{id}/query`，代码中无项目库写操作
- 默认隐藏已完成项目，可在设置中开启

### 日常视图
- 今日 + 近期同屏分栏
- 勾选框调用 `set_task_status`，写入 `完成` 或 `待处理`（`PATCH /v1/pages/{id}`，属性写入使用 `select.name`）
- 删除按钮调用 `delete_task`，通过 `PATCH /v1/pages/{id} { archived: true }` 归档页面；与标记完成是不同操作
- 无状态下拉选择器
- 日期过滤：有效日期严格早于本地今天的事项隐藏（无论是否完成），不远程删除 Notion 数据；今天 → 今日栏，未来 → 近期栏，无日期/无效日期保留
- 本地午夜及 focus/visibility 变化时重渲染，使用缓存的原始任务数据
- 徽章计数未完成活跃任务

### 数据与权限
- 集成能力：查询需要 **Read content**；任务状态/归档需要 **Update content**（非 Insert content）
- 同一个集成令牌同时用于查询和写入；项目查询在应用端只读
- 集成权限作用于集成/访问层面，不按数据库独立设置
- 用户自行填入项目库和任务库的数据库 ID；**公开源码中默认为空**，不含示例 ID
- 需将集成共享给对应数据库
- 令牌存储：Windows 凭据管理器（keyring，`windows-native` 后端）；配置与缓存存本地目录
- 源码中无真实令牌或数据库 ID

---

## 项目结构

```
apps/desktop/
├── package.json                 # Tauri CLI 脚本（dev/build/bundle）
├── package-lock.json
├── ui/                          # 前端（Tauri 内嵌，无构建步骤）
│   ├── index.html
│   ├── styles.css
│   └── app.js
└── src-tauri/
    ├── Cargo.toml
    ├── tauri.conf.json
    ├── installer-hooks.nsi      # NSIS 自定义：安装时询问开机自启、卸载清理
    ├── icons/
    └── src/
        ├── main.rs / lib.rs     # 单实例插件 + Builder
        ├── commands.rs          # Tauri 命令、托盘、窗口锁定/置顶/越界保护
        ├── notion.rs            # 项目库只读查询 + 字段解析
        ├── model.rs             # Settings / FieldMap / Project / 缓存结构
        ├── task_model.rs        # TaskFieldMap / Task / TaskFetchResult / TaskCacheFile
        ├── task_query.rs        # 任务库只读查询
        ├── task_write.rs        # 任务状态修改、事项归档
        ├── store.rs             # 配置/缓存文件 + keyring 令牌
        ├── links.rs             # 注册表探测 Notion 协议 + https 回退
        └── mock.rs              # 演示数据（合成）
```

### 本地数据位置
| 内容 | 位置 |
| --- | --- |
| 配置 `settings.json`、缓存 `cache.json`、`task-cache.json` | `%APPDATA%\NotionProjectCards\` |
| 集成令牌 | Windows 凭据管理器（服务 `notion-project-cards`，用户 `notion-read-token`） |
| 窗口位置/尺寸 | `%APPDATA%\com.fenok.notion-cards\.window-state.json` |
| 开机自启注册表项 | `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` |

---

## 数据库字段映射

程序按列名读取 Notion 属性，列名可在「设置 → 数据库列名映射」里修改。

### 项目库（默认列名）

| 卡片元素 | Notion 列名 | 类型 |
| --- | --- | --- |
| 名称 | `项目` | Title |
| 状态 | `状态` | Status / Select |
| 当前 | `当前阶段` | Rich text |
| 下一步 | `下一步` | Rich text |
| 更新时间 | `最近更新` | Last edited time |
| 领域标签 | `领域` | Select（兼容多选） |
| 打开项目 | `项目主页` | URL（为空回退页面 URL） |
| 当前文档 | `当前文档` | URL |
| 最近讨论 | `最近讨论` | URL |

### 任务库（默认列名）

| 卡片元素 | Notion 列名 | 类型 |
| --- | --- | --- |
| 事项名称 | `事项` | Title |
| 状态 | `状态` | Status / Select |
| 执行者 | `执行者` | Select |
| 类型 | `类型` | Select |
| 领域 | `领域` | Select |
| 日期 | `日期` | Date |
| 关联项目 | `关联项目` | Relation |
| 结果 | `结果` | Rich text |
| 需同步项目 | `需同步项目` | Checkbox |
| 来源 | `来源` | Select |

数据库 ID 支持粘贴 32 位 ID、带连字符 UUID 或整条 Notion URL（自动提取）。

---

## 首次配置

1. 在 Notion「设置 → 开发者/连接」新建**内部集成**：
   - 能力勾选 **Read content** + **Update content**（Update content 用于任务状态修改和归档）
   - 复制密钥（`ntn_` / `secret_` 开头）
2. 在目标数据库右上角「··· → 连接」中添加该集成（项目库和任务库都需要添加）
3. 打开本程序 → 设置：
   - 粘贴密钥，或点「从剪贴板读取」
   - 填入项目库和任务库的数据库 ID（粘贴 URL 或 ID）
   - 保存并刷新；底部显示「Notion 已连接」即成功

---

## 构建

需要：Rust MSVC 工具链、Node.js、WebView2 运行时（Win10/11 通常自带）。

```bash
cd apps/desktop
npm ci
npm run dev      # 开发运行
npm run build    # 构建可执行文件
npm run bundle   # 构建 NSIS 安装包（当前用户安装，免管理员）
```

API 版本：`2022-06-28`（legacy databases query）。

---

## 说明

- 本仓库为**源码快照**，不含预构建安装包；需自行构建
- 演示数据使用合成日期，部分可能因过期而在实际运行时隐藏；不含真实事项
- 默认配置和演示数据与已安装的本地二进制不同
- 拖拽排序仅本地保存，不回写 Notion
- 项目库只读，不提供新建/修改/删除项目的能力
- 任务库有限写入：仅修改状态和归档，不创建新事项、不修改内容正文
- 状态属性写入使用 `select.name` 方式
- 不做多数据库聚合、日历、通知系统
