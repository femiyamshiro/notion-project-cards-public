const { invoke } = window.__TAURI__.core;

let settings = null;
let timerId = null;
let refreshing = false;
let pinned = false;
let lastProjects = [];
let lastTasks = [];
let activeView = "daily";
const taskWrites = new Map();
const taskVersions = new Map();
const taskErrors = new Map();
let projectsRenderKey = null;
let tasksRenderKey = null;
let projectSource = null;
let taskSource = null;
let deferredProjects = null;

function el(tag, cls, text) {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text !== undefined) e.textContent = text;
  return e;
}

/* ---------- 窗口锁定 ---------- */
function applyWindowLock(locked) {
  document.getElementById("panel").classList.toggle("window-locked", locked);
  for (const node of document.querySelectorAll("[data-drag]")) {
    if (locked) node.removeAttribute("data-tauri-drag-region");
    else node.setAttribute("data-tauri-drag-region", "");
  }
  const icon = document.getElementById("lock-icon");
  const btn = document.getElementById("btn-lock");
  if (icon) icon.textContent = locked ? "\u{1F512}" : "\u{1F513}";
  if (btn) {
    btn.classList.toggle("active", locked);
    btn.title = locked
      ? "解锁窗口（恢复拖动和缩放）"
      : "锁定窗口（防止误拖动和缩放）";
  }
}

async function toggleWindowLock() {
  const next = !(settings && settings.windowLocked);
  await invoke("set_window_locked", { locked: next });
  settings = await invoke("get_settings");
  applyWindowLock(!!settings.windowLocked);
}

/* ---------- 一级视图切换 ---------- */
function switchView(view) {
  activeView = view;
  document.querySelectorAll(".view-tab").forEach((t) =>
    t.classList.toggle("active", t.dataset.view === view)
  );
  document.querySelectorAll(".v-pane").forEach((p) =>
    p.classList.toggle("on", p.id === "pane-" + view)
  );
}

/* ---------- 项目卡片（保持现有视觉） ---------- */
const FIELD_KEYS = [
  ["name", "name"],
  ["status", "status"],
  ["stage", "stage"],
  ["nextStep", "next_step"],
  ["decision", "decision"],
  ["updatedAt", "updated_at"],
  ["homeUrl", "home_url"],
  ["docUrl", "doc_url"],
  ["discussUrl", "discuss_url"],
  ["tags", "tags"],
  ["visible", "visible"],
  ["priority", "priority"],
];

function dotColor(status) {
  const s = (status || "").toLowerCase();
  if (/完成|done|complete|已结束/.test(s)) return "#7dd3fc";
  if (/等待|waiting|暂停|搁置|blocked|阻塞/.test(s)) return "#fcd34d";
  if (/注意|attention|风险|卡住|urgent/.test(s)) return "#f87171";
  if (/进行中|active|进行|整理中/.test(s)) return "#5ee0a0";
  return "#9aa6bd";
}

function infoLine(label, value, extraCls = "") {
  if (!value) return null;
  const line = el("div", "line " + extraCls);
  line.title = value;
  line.appendChild(el("span", "lab", label + "："));
  line.appendChild(el("span", "val", value));
  return line;
}

function linkButton(label, url) {
  if (!url) return null;
  const b = el("button", "mini-link", label);
  b.title = url;
  b.addEventListener("click", (e) => {
    e.stopPropagation();
    invoke("open_project_link", { url }).catch(console.error);
  });
  return b;
}

function renderCard(p) {
  const card = el("div", "card");
  card.dataset.id = p.id;
  card.title = "按住卡片空白处可拖动排序";
  const dot = dotColor(p.status);
  card.style.setProperty("--dot", dot);
  card.style.setProperty("--dot-glow", dot + "99");

  card.appendChild(el("div", "card-name", p.name));

  const statusLine = el("div", "status-line");
  statusLine.appendChild(el("span", "status-dot"));
  statusLine.appendChild(el("span", "status-text", p.status || "—"));
  if (p.tags && p.tags.length) statusLine.appendChild(el("span", "tag", p.tags[0]));
  card.appendChild(statusLine);

  const stage = infoLine("当前", p.stage);
  const next = infoLine("下一步", p.nextStep, "next");
  if (stage) card.appendChild(stage);
  if (next) card.appendChild(next);

  const foot = el("div", "card-foot");
  if (p.homeUrl) {
    const open = el("button", "open-btn", "打开项目");
    open.title = p.homeUrl;
    open.addEventListener("click", (e) => {
      e.stopPropagation();
      invoke("open_project_link", { url: p.homeUrl }).catch(console.error);
    });
    foot.appendChild(open);
  }
  [linkButton("当前文档", p.docUrl), linkButton("最近讨论", p.discussUrl)]
    .forEach((b) => b && foot.appendChild(b));
  foot.appendChild(el("span", "foot-date", p.updatedAt || "—"));
  card.appendChild(foot);
  return card;
}

function renderProjects(result) {
  const host = document.getElementById("pane-projects");
  const list = result.projects || [];
  const key = JSON.stringify([list, result.error || ""]);
  document.getElementById("updated-label").textContent = result.updatedAt
    ? "更新于 " + result.updatedAt : "—";
  // Retain nodes, scroll and any active drag when a refresh has no visual change.
  if (drag.active) {
    deferredProjects = result;
    return;
  }
  if (key === projectsRenderKey) return;
  projectsRenderKey = key;
  const scrollTop = host.scrollTop;
  host.innerHTML = "";
  lastProjects = list;
  if (!list.length) {
    host.appendChild(
      el("div", "hint", result.error ? result.error : "没有可显示的项目")
    );
  } else {
    list.forEach((p) => host.appendChild(renderCard(p)));
  }
  document.getElementById("updated-label").textContent = result.updatedAt
    ? "更新于 " + result.updatedAt
    : "—";
  bindProjectDragSort(host);
  host.scrollTop = scrollTop;
}

/* ---------- 任务行（今日 / 近期通用） ---------- */
function taskRow(t) {
  const row = el("div", "task");
  row.dataset.id = t.id;

  // 勾选完成
  const check = el("button", "t-check" + (/完成|done/.test(t.status) ? " done" : ""));
  check.type = "button";
  check.title = /完成|done/.test(t.status) ? "标记为未完成" : "标记完成";
  check.setAttribute("aria-label", check.title);
  check.addEventListener("click", (e) => {
    e.stopPropagation();
    toggleTaskDone(t, check, row);
  });
  row.appendChild(check);

  const main = el("div", "t-main");
  main.appendChild(el("div", "t-name" + (/完成|done/.test(t.status) ? " done" : ""), t.name));

  const meta = el("div", "t-meta");
  if (t.assignee) meta.appendChild(el("span", "pill " + assigneeClass(t.assignee), t.assignee));
  if (t.area) meta.appendChild(el("span", "pill area", t.area));
  if (t.kind && t.kind !== "普通工作") meta.appendChild(el("span", "pill", t.kind));
  if (t.need_sync) {
    const s = el("span", "pill sync", "需同步");
    s.title = "完成并写入结果后，由 GPT 判断是否更新项目层";
    meta.appendChild(s);
  }
  main.appendChild(meta);

  if (t.result) {
    const r = el("div", "t-result");
    r.title = t.result;
    r.textContent = "结果：" + t.result;
    main.appendChild(r);
  }

  row.appendChild(statusDot(t.status));
  row.appendChild(main);
  applyTaskFeedback(row, t.id);
  return row;
}

function statusDot(status) {
  const wrap = el("span", "t-status");
  const d = el("span", "t-dot");
  d.style.background = dotColor(status);
  wrap.appendChild(d);
  wrap.title = status || "";
  return wrap;
}

function assigneeClass(name) {
  if (name === "我") return "me";
  if (name === "WorkBuddy") return "wb";
  return "";
}

function applyTaskFeedback(row, id) {
  const pending = taskWrites.has(id);
  const error = taskErrors.get(id);
  const check = row.querySelector(".t-check");
  row.classList.toggle("pending", pending);
  row.setAttribute("aria-busy", String(pending));
  check.disabled = pending;
  check.setAttribute("aria-label", pending ? "正在同步状态" : check.title);
  let feedback = row.querySelector(".t-feedback");
  if (!pending && !error) {
    if (feedback) feedback.remove();
    return;
  }
  if (!feedback) {
    feedback = el("div", "t-feedback");
    feedback.setAttribute("role", "status");
    row.querySelector(".t-main").appendChild(feedback);
  }
  feedback.classList.toggle("error", !!error && !pending);
  feedback.textContent = pending ? "同步中…" : "同步失败，点击方框重试";
  feedback.title = error || "正在等待 Notion 确认";
}

function updateTaskFeedback(id) {
  for (const row of document.querySelectorAll(".task")) {
    if (row.dataset.id === id) applyTaskFeedback(row, id);
  }
}

async function toggleTaskDone(t) {
  if (taskWrites.has(t.id)) return;
  const current = lastTasks.find((item) => item.id === t.id) || t;
  const status = /完成|done/.test(current.status) ? "待处理" : "完成";
  taskWrites.set(t.id, status);
  taskVersions.set(t.id, (taskVersions.get(t.id) || 0) + 1);
  taskErrors.delete(t.id);
  updateTaskFeedback(t.id); // Synchronous feedback, before the first await.
  try {
    await invoke("set_task_status", { taskId: t.id, status });
    t.status = status;
    lastTasks = lastTasks.map((item) => item.id === t.id ? { ...item, status } : item);
    taskWrites.delete(t.id);
    taskVersions.set(t.id, (taskVersions.get(t.id) || 0) + 1);
    renderTasks(lastTasks); // Update grouping, badge and status dot together.
  } catch (e) {
    taskErrors.set(t.id, typeof e === "string" ? e : e?.message || String(e));
  } finally {
    taskWrites.delete(t.id);
    updateTaskFeedback(t.id);
  }
}

function mergeRefreshedTasks(tasks, versions, pendingAtStart) {
  const current = new Map(lastTasks.map((t) => [t.id, t]));
  const protectedIds = new Set([...pendingAtStart, ...taskWrites.keys()]);
  for (const [id, version] of taskVersions) {
    if (version !== (versions.get(id) || 0)) protectedIds.add(id);
  }
  const seen = new Set();
  const merged = tasks.map((task) => {
    seen.add(task.id);
    return protectedIds.has(task.id) && current.has(task.id)
      ? { ...task, status: current.get(task.id).status } : task;
  });
  // A stale response may omit a just-completed task entirely.
  for (const id of protectedIds) {
    if (!seen.has(id) && current.has(id)) merged.push(current.get(id));
  }
  return merged;
}
async function deleteTask(id, name) {
  if (!window.confirm(`确定删除「${name}」？该事项会在 Notion 中被归档。`)) return;
  try {
    await invoke("delete_task", { taskId: id });
    lastTasks = lastTasks.filter((t) => t.id !== id);
    renderTasks(lastTasks);
  } catch (e) {
    alert("删除失败：" + (typeof e === "string" ? e : e?.message || String(e)));
  }
}

/* ---------- 今日：严格按 日期=今天 过滤，再按状态分组 ---------- */
function renderToday(tasks) {
  const host = document.getElementById("today-list");
  host.innerHTML = "";

  const todayStr = todayIso();
  const todays = tasks.filter((t) => t.date && dayLabel(t.date) === todayStr);

  const groups = [
    { title: "今天要做", test: (t) => t.status === "待处理" || t.status === "下一步" },
    { title: "进行中", test: (t) => t.status === "进行中" },
    { title: "等待", test: (t) => t.status === "等待" },
    { title: "已完成", test: (t) => /完成|done/.test(t.status) },
  ];

  let any = false;
  for (const g of groups) {
    const items = todays.filter(g.test);
    if (!items.length) continue;
    any = true;
    const title = el("div", "sec-title");
    title.appendChild(el("span", "", g.title));
    title.appendChild(el("span", "n", String(items.length)));
    host.appendChild(title);
    items.forEach((t) => host.appendChild(taskRow(t)));
  }
  if (!any) host.appendChild(el("div", "hint", "今天没有安排事项。"));
}

/* ---------- 日期工具 ---------- */
function dayLabel(iso) {
  return iso.slice(0, 10);
}

/* ---------- 近期分组（单列纵向，不分栏） ---------- */
function renderSoon(tasks) {
  const host = document.getElementById("soon-list");
  host.innerHTML = "";

  const todayStr = todayIso();
  const td = new Date(todayStr + "T00:00:00");

  const buckets = { tomorrow: [], dayAfter: [], later: [], unscheduled: [] };
  for (const t of tasks) {
    if (!t.date || !isValidTaskDate(t.date)) {
      buckets.unscheduled.push(t);
      continue;
    }
    const d = dayLabel(t.date);
    if (d < todayStr) {
      continue;
    }
    if (d === todayStr) {
      continue;
    }
    const dd = new Date(d + "T00:00:00");
    const diff = Math.round((dd - td) / 86400000);
    if (diff === 1) buckets.tomorrow.push(t);
    else if (diff === 2) buckets.dayAfter.push(t);
    else buckets.later.push(t);
  }

  const sections = [
    ["明天", buckets.tomorrow],
    ["后天", buckets.dayAfter],
    ["本周稍后", buckets.later],
    ["未安排日期", buckets.unscheduled],
  ];

  let any = false;
  for (const [title, items] of sections) {
    if (!items.length) continue;
    any = true;
    items.sort((a, b) => (a.date < b.date ? -1 : 1));
    const head = el("div", "sec-title");
    head.appendChild(el("span", "", title));
    head.appendChild(el("span", "n", String(items.length)));
    host.appendChild(head);
    items.forEach((t) => host.appendChild(taskRow(t)));
  }
  if (!any) host.appendChild(el("div", "hint", "近期没有安排事项。"));
}

/* ---------- 任务总渲染 ---------- */
function renderTasks(tasks) {
  lastTasks = tasks;
  const key = JSON.stringify([todayIso(), tasks]);
  if (key === tasksRenderKey) return;
  tasksRenderKey = key;
  const todayHost = document.getElementById("today-list");
  const soonHost = document.getElementById("soon-list");
  const todayScroll = todayHost.scrollTop;
  const soonScroll = soonHost.scrollTop;
  renderToday(tasks);
  renderSoon(tasks);
  todayHost.scrollTop = todayScroll;
  soonHost.scrollTop = soonScroll;
  const todayStr = todayIso();
  const todayCount = tasks.filter(
    (t) =>
      t.date &&
      isValidTaskDate(t.date) &&
      dayLabel(t.date) === todayStr &&
      !/完成/.test(t.status)
  ).length;
  const futureCount = tasks.filter(
    (t) => t.date && isValidTaskDate(t.date) && dayLabel(t.date) > todayStr
  ).length;
  const undatedCount = tasks.filter(
    (t) => !t.date || !isValidTaskDate(t.date)
  ).length;
  const badge = document.getElementById("badge-daily");
  if (badge) badge.textContent = todayCount + futureCount + undatedCount;
}

function todayIso() {
  const d = new Date();
  return (
    d.getFullYear() +
    "-" +
    String(d.getMonth() + 1).padStart(2, "0") +
    "-" +
    String(d.getDate()).padStart(2, "0")
  );
}

function parseLocalDate(iso) {
  if (!iso) return null;
  const m = /^(\d{4})-(\d{2})-(\d{2})/.exec(String(iso));
  if (!m) return null;
  const y = +m[1], mo = +m[2], d = +m[3];
  if (mo < 1 || mo > 12 || d < 1 || d > 31) return null;
  const dt = new Date(y, mo - 1, d);
  if (dt.getFullYear() !== y || dt.getMonth() !== mo - 1 || dt.getDate() !== d) return null;
  return dt;
}

function isValidTaskDate(iso) {
  return parseLocalDate(iso) !== null;
}

/* ---------- 状态栏 ---------- */
function setStatus(result) {
  const dot = document.getElementById("conn-dot");
  const text = document.getElementById("conn-text");
  const badge = document.getElementById("src-badge");
  dot.className = "conn-dot";
  text.className = "conn-text";
  const map = {
    live: ["online", "Notion 已连接", "实时"],
    cache: ["offline", "离线 · 显示上次缓存", "缓存"],
    mock: [
      "offline",
      result && result.error ? result.error : "演示数据（未连接 Notion）",
      "示例",
    ],
    error: ["error", result ? result.error : "读取失败", "错误"],
  };
  const [cls, label, tag] = map[result?.source] || map.error;
  dot.classList.add(cls);
  if (cls === "offline") text.classList.add("warn");
  if (cls === "error") text.classList.add("err");
  text.textContent = label;
  text.title = result?.error || "";
  badge.textContent = tag;
}

/* ---------- 项目拖拽排序 ---------- */
const drag = {
  active: false, card: null, ghost: null,
  startX: 0, startY: 0, offsetX: 0, offsetY: 0,
  lastX: 0, lastY: 0, moved: false,
};
let dragBound = false;

function bindProjectDragSort(host) {
  if (dragBound) return;
  dragBound = true;

  host.addEventListener("mousedown", (e) => {
    if (e.button !== 0) return;
    if (e.target.closest("button,a,input,select,textarea")) return;
    const card = e.target.closest(".card");
    if (!card) return;
    drag.active = true;
    drag.card = card;
    drag.startX = e.clientX;
    drag.startY = e.clientY;
    drag.offsetX = e.clientX - card.getBoundingClientRect().left;
    drag.offsetY = e.clientY - card.getBoundingClientRect().top;
    drag.moved = false;
  });

  document.addEventListener("mousemove", (e) => {
    if (!drag.active || !drag.card) return;
    const dx = e.clientX - drag.startX;
    const dy = e.clientY - drag.startY;
    if (!drag.moved && Math.hypot(dx, dy) < 4) return;
    if (!drag.moved) {
      drag.moved = true;
      startFloating(drag.card, host);
    }
    drag.lastX = e.clientX;
    drag.lastY = e.clientY;
    drag.card.style.left = e.clientX - drag.offsetX + "px";
    drag.card.style.top = e.clientY - drag.offsetY + "px";
    updateAutoScroll(host, e.clientY);

    const after = getDragAfterElement(host, e.clientX, e.clientY);
    const ghost = drag.ghost;
    const needsMove =
      ghost &&
      (after == null
        ? ghost.nextElementSibling !== null
        : ghost.nextElementSibling !== after);
    if (!needsMove) return;

    const others = [...host.querySelectorAll(".card:not(.dragging)")];
    const prev = new Map(
      others.map((c) => {
        const r = c.getBoundingClientRect();
        return [c, { x: r.left, y: r.top }];
      })
    );
    if (after == null) host.appendChild(ghost);
    else host.insertBefore(ghost, after);
    for (const c of others) {
      const old = prev.get(c);
      if (!old) continue;
      const r = c.getBoundingClientRect();
      const ox = old.x - r.left;
      const oy = old.y - r.top;
      if (ox === 0 && oy === 0) continue;
      c.animate(
        [
          { transform: `translate(${ox}px, ${oy}px)` },
          { transform: "translate(0,0)" },
        ],
        { duration: 180, easing: "cubic-bezier(0.2,0.8,0.2,1)" }
      );
    }
  });

  let scrollRaf = null;
  let scrollDir = 0;
  let scrollHost = null;

  function updateAutoScroll(h, clientY) {
    scrollHost = h;
    const rect = h.getBoundingClientRect();
    const EDGE = 70;
    if (clientY < rect.top + EDGE) scrollDir = -1;
    else if (clientY > rect.bottom - EDGE) scrollDir = 1;
    else scrollDir = 0;
    if (scrollDir !== 0 && scrollRaf === null)
      scrollRaf = requestAnimationFrame(autoScrollTick);
  }

  function autoScrollTick() {
    if (scrollDir !== 0 && scrollHost) {
      const rect = scrollHost.getBoundingClientRect();
      const EDGE = 70;
      let speed = 0;
      if (scrollDir < 0) speed = Math.max(6, (rect.top + EDGE - drag.lastY) * 0.5);
      else speed = Math.max(6, (drag.lastY - (rect.bottom - EDGE)) * 0.5);
      scrollHost.scrollTop += scrollDir * speed;
      const after = getDragAfterElement(scrollHost, drag.lastX, drag.lastY);
      const ghost = drag.ghost;
      if (ghost) {
        if (after == null) {
          if (ghost.nextElementSibling !== null) scrollHost.appendChild(ghost);
        } else if (ghost.nextElementSibling !== after)
          scrollHost.insertBefore(ghost, after);
      }
      scrollRaf = requestAnimationFrame(autoScrollTick);
    } else scrollRaf = null;
  }

  function startFloating(card, h) {
    const r = card.getBoundingClientRect();
    const ghost = document.createElement("div");
    ghost.className = "card-ghost";
    ghost.style.width = r.width + "px";
    ghost.style.height = r.height + "px";
    h.insertBefore(ghost, card);
    drag.ghost = ghost;
    card.classList.add("dragging");
    card.style.position = "fixed";
    card.style.left = r.left + "px";
    card.style.top = r.top + "px";
    card.style.width = r.width + "px";
    card.style.margin = "0";
    document.body.classList.add("dragging-card");
  }

  function stopFloating() {
    if (drag.ghost) {
      drag.ghost.remove();
      drag.ghost = null;
    }
    if (drag.card) {
      drag.card.style.position = "";
      drag.card.style.left = "";
      drag.card.style.top = "";
      drag.card.style.width = "";
      drag.card.style.margin = "";
    }
  }

  const endDrag = () => {
    if (!drag.active) return;
    const wasMoved = drag.moved;
    stopFloating();
    const h = document.getElementById("pane-projects");
    if (drag.card) {
      const c = drag.card;
      c.classList.remove("dragging");
      if (drag.ghost) h.insertBefore(c, drag.ghost);
      stopFloating();
      if (wasMoved) {
        c.animate(
          [{ transform: "scale(1.03)" }, { transform: "scale(1)" }],
          { duration: 150, easing: "cubic-bezier(0.2,0.8,0.2,1)" }
        );
      }
      c.style.transform = "";
    }
    document.body.classList.remove("dragging-card");
    drag.active = false;
    drag.card = null;
    drag.moved = false;
    if (wasMoved && h) persistOrder(h);
    if (deferredProjects) {
      const result = deferredProjects;
      deferredProjects = null;
      // Apply fresh card content after dragging; retain the user's chosen order.
      if (wasMoved && h) {
        const order = new Map([...h.querySelectorAll(".card")].map((c, i) => [c.dataset.id, i]));
        result.projects = [...(result.projects || [])].sort((a, b) =>
          (order.get(a.id) ?? Infinity) - (order.get(b.id) ?? Infinity));
      }
      renderProjects(result);
    }
  };
  document.addEventListener("mouseup", endDrag);
}

function getDragAfterElement(host, x, y) {
  const cards = [...host.querySelectorAll(".card:not(.dragging)")];
  let best = null;
  let bestDist = Infinity;
  for (const card of cards) {
    const b = card.getBoundingClientRect();
    const cx = b.left + b.width / 2;
    const cy = b.top + b.height / 2;
    const dist = (x - cx) ** 2 + (y - cy) ** 2;
    if (dist < bestDist) {
      bestDist = dist;
      best = card;
    }
  }
  if (!best) return null;
  const b = best.getBoundingClientRect();
  const pastVertical = y > b.top + b.height / 2;
  const pastHorizontal = x > b.left + b.width / 2;
  const after = pastVertical || (pastHorizontal && y >= b.top && y <= b.bottom);
  if (after) {
    const idx = cards.indexOf(best);
    return cards[idx + 1] ?? null;
  }
  return best;
}

async function persistOrder(host) {
  const ids = [...host.querySelectorAll(".card")].map((c) => c.dataset.id);
  try {
    await invoke("set_project_order", { order: ids });
  } catch (e) {
    console.error("保存排序失败", e);
  }
}

/* ---------- 刷新 ---------- */
function updateRefreshStatus() {
  const entries = [["项目", projectSource], ["事项", taskSource]];
  const labels = { live: "实时", cache: "缓存", mock: "示例", loading: "读取中", error: "读取失败" };
  if (entries.every(([, result]) => result?.source === "live")) {
    setStatus({ source: "live" });
    return;
  }
  const failed = entries.some(([, result]) => result?.source === "error");
  setStatus({
    source: failed ? "error" : "cache",
    error: entries.map(([name, result]) => name + "：" +
      (labels[result?.source] || "未读取") + (result?.error ? "（" + result.error + "）" : "")).join(" · "),
  });
  document.getElementById("conn-text").textContent = entries.map(([name, result]) =>
    name + "：" + (labels[result?.source] || "未读取")).join(" · ");
  document.getElementById("src-badge").textContent = failed ? "错误" : "混合";
}

async function refresh() {
  if (refreshing) return;
  refreshing = true;
  const btn = document.getElementById("btn-refresh");
  btn.classList.add("spinning");
  btn.disabled = true;
  const versions = new Map(taskVersions);
  const pendingAtStart = new Set(taskWrites.keys());
  projectSource = { source: "loading" };
  taskSource = { source: "loading" };
  updateRefreshStatus();
  const fetchPart = async (command, apply, setSource) => {
    try {
      const result = await invoke(command);
      apply(result);
      setSource(result);
    } catch (e) {
      setSource({ source: "error", error: typeof e === "string" ? e : e?.message || String(e) });
    }
    updateRefreshStatus();
  };
  try {
    await Promise.all([
      fetchPart("refresh_projects", renderProjects, (r) => { projectSource = r; }),
      fetchPart("refresh_tasks", (r) => renderTasks(mergeRefreshedTasks(r.tasks || [], versions, pendingAtStart)),
        (r) => { taskSource = r; }),
    ]);
  } finally {
    refreshing = false;
    btn.disabled = false;
    btn.classList.remove("spinning");
  }
}
function scheduleRefresh() {
  if (timerId) clearInterval(timerId);
  const minutes = Math.max(1, settings?.refreshMinutes || 5);
  timerId = setInterval(refresh, minutes * 60 * 1000);
}

let midnightTimerId = null;
let lastKnownToday = todayIso();

function scheduleMidnightReRender() {
  if (midnightTimerId) clearTimeout(midnightTimerId);
  const now = new Date();
  const tomorrow = new Date(
    now.getFullYear(),
    now.getMonth(),
    now.getDate() + 1,
    0,
    0,
    1
  );
  const ms = tomorrow - now;
  midnightTimerId = setTimeout(() => {
    rerenderIfDateChanged();
    scheduleMidnightReRender();
  }, ms);
}

function rerenderIfDateChanged() {
  const now = todayIso();
  if (now !== lastKnownToday) {
    lastKnownToday = now;
    if (lastTasks.length) renderTasks(lastTasks);
  }
}

/* ---------- 设置弹窗 ---------- */
function fieldInputs() {
  const out = {};
  document.querySelectorAll("[data-field]").forEach((input) => {
    out[input.getAttribute("data-field")] = input;
  });
  return out;
}

function openSettings() {
  document.getElementById("settings-error").textContent = "";
  document.getElementById("cfg-database").value = settings.databaseId || "";
  document.getElementById("cfg-interval").value = settings.refreshMinutes || 5;
  document.getElementById("cfg-demo").checked = !!settings.demoMode;
  document.getElementById("cfg-show-done").checked = !!settings.showDone;
  document.getElementById("cfg-autostart").checked = !!settings.autoStart;
  document.getElementById("cfg-token").value = "";
  document.getElementById("token-state").textContent = settings.hasToken
    ? "已保存令牌（留空保存则保持不变）"
    : "尚未保存令牌";
  document.getElementById("data-dir").textContent = settings.dataDir
    ? "本地数据位置：" + settings.dataDir
    : "";
  const inputs = fieldInputs();
  const f = settings.fields || {};
  FIELD_KEYS.forEach(([attr, key]) => {
    inputs[attr].value = f[key] || "";
  });
  document.getElementById("settings-overlay").classList.add("show");
}

function closeSettings() {
  document.getElementById("settings-overlay").classList.remove("show");
}

async function saveSettingsFromModal() {
  const err = document.getElementById("settings-error");
  err.textContent = "";
  const token = document.getElementById("cfg-token").value.trim();
  const autoStart = document.getElementById("cfg-autostart").checked;
  const demo = document.getElementById("cfg-demo").checked;
  const showDone = document.getElementById("cfg-show-done").checked;
  const interval = parseInt(document.getElementById("cfg-interval").value, 10) || 5;
  const databaseId = document.getElementById("cfg-database").value.trim();

  const fields = {};
  const inputs = fieldInputs();
  FIELD_KEYS.forEach(([attr, key]) => {
    fields[key] = inputs[attr].value.trim();
  });

  try {
    if (token) await invoke("save_token", { token });
    await invoke("save_settings", {
      settings: {
        database_id: databaseId,
        refresh_minutes: interval,
        demo_mode: demo,
        show_done: showDone,
        fields,
      },
    });
    await invoke("set_auto_start", { enabled: autoStart });
    closeSettings();
    settings = await invoke("get_settings");
    scheduleRefresh();
    await refresh();
  } catch (e) {
    err.textContent = typeof e === "string" ? e : e?.message || String(e);
  }
}

/* ---------- 启动 ---------- */
window.addEventListener("DOMContentLoaded", async () => {
  document.getElementById("btn-refresh").addEventListener("click", refresh);
  document.getElementById("btn-close").addEventListener("click", () => invoke("quit_app"));
  document
    .getElementById("btn-minimize")
    .addEventListener("click", () => invoke("hide_to_tray"));
  document
    .getElementById("btn-open-integrations")
    .addEventListener("click", () =>
      invoke("open_project_link", {
        url: "https://www.notion.so/profile/integrations",
      }).catch(console.error)
    );
  document.getElementById("btn-settings").addEventListener("click", openSettings);
  document.getElementById("btn-footer-settings").addEventListener("click", openSettings);
  document.getElementById("settings-cancel").addEventListener("click", closeSettings);
  document.getElementById("settings-save").addEventListener("click", saveSettingsFromModal);
  document.getElementById("btn-clear-token").addEventListener("click", async () => {
    try {
      await invoke("clear_token");
      document.getElementById("token-state").textContent = "令牌已清除";
      settings = await invoke("get_settings");
    } catch (e) {
      console.error(e);
    }
  });
  document.getElementById("btn-paste-token").addEventListener("click", async () => {
    const state = document.getElementById("token-state");
    try {
      const ok = await invoke("save_token_from_clipboard");
      if (ok) {
        state.textContent = "已从剪贴板读取并保存令牌";
        settings = await invoke("get_settings");
        await refresh();
      } else {
        state.textContent = "剪贴板里不是 Notion 令牌（应以 ntn_ 或 secret_ 开头）";
      }
    } catch (e) {
      state.textContent = typeof e === "string" ? e : e?.message || String(e);
    }
  });
  document.getElementById("btn-pin").addEventListener("click", async () => {
    try {
      pinned = await invoke("toggle_always_on_top");
      document.getElementById("btn-pin").classList.toggle("active", pinned);
    } catch (e) {
      console.error(e);
    }
  });
  document.getElementById("btn-lock").addEventListener("click", toggleWindowLock);

  document.querySelectorAll(".view-tab").forEach((t) =>
    t.addEventListener("click", () => switchView(t.dataset.view))
  );

  document.getElementById("settings-overlay").addEventListener("click", (e) => {
    if (e.target.id === "settings-overlay") closeSettings();
  });

  settings = await invoke("get_settings");
  applyWindowLock(!!settings.windowLocked);
  switchView(activeView);
  scheduleRefresh();
  scheduleMidnightReRender();
  document.addEventListener("visibilitychange", () => {
    if (!document.hidden) rerenderIfDateChanged();
  });
  window.addEventListener("focus", () => rerenderIfDateChanged());
  refresh();
});
