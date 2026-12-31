// PagePilot desktop — giao diện (JS thuần, không cần build). Gọi lõi Rust qua Tauri.
const T = window.__TAURI__;
const invoke = T.core.invoke;
const $ = (s, el = document) => el.querySelector(s);
const $$ = (s, el = document) => [...el.querySelectorAll(s)];
const esc = (s) => String(s ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]);

let CFG = null;      // config.toml (dạng JSON)
let UI = {};         // ui.json: danh sách page, thông tin page…
let DATA_DIR = "";
let STATUS = {};
let selectedPost = null;
let postFilter = "all";
let logNext = 0;

function toast(msg) {
  const t = $("#toast");
  t.textContent = msg;
  t.classList.add("show");
  clearTimeout(toast._t);
  toast._t = setTimeout(() => t.classList.remove("show"), 3500);
}

async function call(cmd, args = {}, okMsg) {
  try {
    const r = await invoke(cmd, args);
    if (okMsg) toast(typeof okMsg === "function" ? okMsg(r) : okMsg);
    return r;
  } catch (e) {
    toast("Lỗi: " + e);
    throw e;
  } finally {
    refresh();
  }
}

// ---------------- Điều hướng ----------------
function go(page) {
  $$("nav.sidebar button[data-go]").forEach((b) => b.classList.toggle("active", b.dataset.go === page));
  $$(".page").forEach((p) => p.classList.toggle("active", p.id === "p-" + page));
  if (page === "posts") loadPosts();
  if (page === "settings") renderSettings();
  if (page === "log") pollLogs();
  if (page === "care") renderCare();
  if (page === "radar") renderRadar();
}
document.addEventListener("click", (e) => {
  const g = e.target.closest("[data-go]");
  if (g) go(g.dataset.go);
});

// ---------------- Trạng thái ----------------
// Trạng thái bài: chấm màu + chữ (không dùng emoji để đồng bộ trên Mac/Windows)
const STATUS_LABEL = {
  published: ["Đã đăng", "ok"],
  approved: ["Chờ đăng", "info"],
  pending: ["Chờ duyệt", "warn"],
  rewriting: ["Đang viết lại", "warn"],
  publishing: ["Đang đăng", "info"],
  rejected: ["Đã bỏ", "neutral"],
  low: ["Chưa đạt điểm", "neutral"],
  draft: ["Nháp", "neutral"],
};
const tag = (status) => {
  const [l, c] = STATUS_LABEL[status] || STATUS_LABEL.draft;
  return `<span class="tag ${c}"><span class="pip" aria-hidden="true"></span>${l}</span>`;
};
const scoreBox = (s) => `<span class="score ${s >= (CFG?.page.min_score ?? 80) ? "ok" : "warn"}" aria-label="Điểm ${s} trên 100">${s}</span>`;

function hasAI() {
  return (CFG?.llm || []).length > 0 || (CFG?.models.use_claude && CFG?.secrets.anthropic_api_key);
}
const hasTG = () => CFG?.secrets.telegram_bot_token && CFG?.telegram.chat_id;
const hasFB = () => CFG?.facebook.page_id && CFG?.secrets.facebook_page_token;
const pageName = () => UI.fb?.name || CFG?.page.name || "PagePilot";

async function refresh() {
  try {
    STATUS = await invoke("status");
  } catch (e) {
    return;
  }
  UI = STATUS.ui || UI;
  const run = STATUS.running;
  $("#side-dot").classList.toggle("on", run);
  $("#side-run").textContent = run ? "Đang chạy" : "Đã dừng";
  $("#ov-state").textContent = run ? "Đang chạy" : "Đã dừng";
  $("#ov-live").innerHTML = run ? `<span class="tag ok">⚡ Hoạt động</span>` : "";
  const btn = $("#btn-run");
  btn.textContent = run ? "Dừng" : "Bắt đầu chạy";
  btn.className = run ? "btn big" : "btn primary big";
  btn.disabled = !run && !(hasAI() && hasTG());
  const next = (STATUS.upcoming || [])[0];
  $("#ov-detail").textContent = !hasAI() || !hasTG()
    ? "Hoàn tất thiết lập bên dưới để bắt đầu."
    : run
      ? (next ? `Lượt tới ${next.time} ${next.day} · ${CFG.page.auto_publish ? "tự duyệt bài đủ điểm" : "duyệt qua Telegram"}` : "Đang bốc lịch…")
      : `Lịch: ${CFG.page.schedule_mode === "fixed" ? "giờ cố định " + CFG.page.post_times.join(", ") : `${CFG.page.posts_per_day} bài/ngày, giờ ngẫu nhiên ${CFG.page.window_start}–${CFG.page.window_end}`}. Bấm Bắt đầu chạy.`;
  $("#ov-chips").innerHTML = STATUS.plan_today
    ? `<span class="muted small">Hôm nay</span>` + STATUS.plan_today.split(" · ").map((t) => `<span class="tag ${t.endsWith("✓") ? "ok" : "brand"}">${esc(t)}</span>`).join("")
    : "";
  $("#ov-sub").textContent = UI.fb?.name ? `Đang vận hành page ${UI.fb.name}` : CFG?.page.name || "";
  $("#ov-page").innerHTML = UI.fb?.name
    ? `<div class="avatar">${UI.fb.picture ? `<img src="${esc(UI.fb.picture)}" alt="">` : esc(UI.fb.name[0])}</div><div><b>${esc(UI.fb.name)}</b><div class="muted small">${UI.fb.followers != null ? Number(UI.fb.followers).toLocaleString("vi-VN") + " người theo dõi" : "Facebook Page"}</div></div>`
    : "";
  $("#m-pub").textContent = STATUS.stats.published;
  $("#m-today").textContent = STATUS.stats.today;
  $("#m-pending").textContent = STATUS.stats.pending;
  renderSetup();
  renderQueue();
  renderBusy();
}

function renderSetup() {
  const fbIssue = UI.fb?.issue;
  const rows = [
    [hasAI(), "AI viết bài", "Key Gemini/Groq miễn phí, LM Studio trên máy, hoặc Claude"],
    [hasTG(), "Bot Telegram", "Để nhận bài và bấm duyệt"],
    [hasFB() && !fbIssue, "Facebook Page", fbIssue || "Để đăng bài lên page"],
  ];
  const done = rows.every((r) => r[0]);
  $("#ov-setup").style.display = done ? "none" : "";
  $("#ov-setup").innerHTML = `<h3>Thiết lập</h3><div class="muted" style="margin-bottom:8px">Cần 3 kết nối để app tự vận hành page. Bài thử chỉ cần AI.</div>` +
    rows.map(([ok, t, d]) => `<div class="row" style="padding:8px 0"><span aria-hidden="true" style="color:${ok ? "var(--success)" : "var(--muted)"}">${ok ? "●" : "○"}</span><div style="flex:1"><b>${t}</b><div class="muted small">${ok ? "Đã kết nối" : esc(d)}</div></div>${ok ? "" : `<button class="btn" data-go="settings">Thiết lập</button>`}</div>`).join(`<div class="divider"></div>`);
}

function renderQueue() {
  const el = $("#ov-queue");
  if (!CFG?.page.batch_mode) { el.style.display = "none"; return; }
  el.style.display = "";
  const up = STATUS.upcoming || [];
  el.innerHTML = `<div class="row between"><h3 style="margin:0">Lịch đăng sắp tới</h3><div class="row"><span class="muted">Viết lô lúc ${esc(CFG.page.batch_time)}</span><button class="btn" id="q-batch">Viết lô ngay</button></div></div>` +
    (up.length === 0 ? `<div class="muted" style="margin-top:8px">Chưa có lịch. Bấm Bắt đầu chạy hoặc Viết lô ngay để app bốc giờ đăng.</div>` :
      up.slice(0, 6).map((s) => `<div class="list-row" ${s.post_id ? `data-post="${s.post_id}"` : ""}><div style="width:72px"><b>${esc(s.time)}</b><div class="muted small">${esc(s.day)}</div></div>${s.post_id ? `<span class="tag info">#${s.post_id}</span><span class="ellipsis" style="flex:1">${esc(s.title)}</span><span class="muted">›</span>` : `<span class="muted">Trống — ${STATUS.stats.pending > 0 ? `còn ${STATUS.stats.pending} bài chờ bạn duyệt` : "app sẽ viết bài lúc đến giờ"}</span>`}</div>`).join(""));
  $("#q-batch").onclick = batchNow;
}

function renderBusy() {
  const b = STATUS.busy;
  $("#busybar").classList.toggle("show", !!b);
  $("#busy-label").textContent = b ? b + "…" : "";
  $("#busy-hint").textContent = b && /bài|lô/i.test(b) ? "AI đang chọn đề, đọc nguồn, lấy ảnh, viết và chấm điểm. Mỗi bài thường 1–5 phút." : "";
  $$("[data-needs-idle]").forEach((x) => (x.disabled = !!b));
}

// ---------------- Bài viết ----------------
async function loadRecent() {
  const rows = await invoke("posts", { filter: "all" });
  $("#ov-recent").innerHTML = rows.length === 0
    ? `<div class="muted">Chưa có bài nào. Bấm "Tạo bài thử" để bắt đầu.</div>`
    : rows.slice(0, 6).map((p) => `<div class="list-row" data-post="${p.id}">${scoreBox(p.score)}<div style="flex:1;min-width:0"><div class="ellipsis">${esc(p.title)}</div><div class="muted small">#${p.id} · ${esc(p.created)}</div></div>${tag(p.status)}<span class="muted">›</span></div>`).join("");
}
document.addEventListener("click", (e) => {
  const r = e.target.closest("[data-post]");
  if (r) { selectedPost = Number(r.dataset.post); go("posts"); }
});

async function loadPosts() {
  const rows = await invoke("posts", { filter: postFilter });
  if (selectedPost == null && rows.length) selectedPost = rows[0].id;
  $("#post-list").innerHTML = rows.length === 0 ? `<div class="muted">Chưa có bài nào.</div>` :
    rows.map((p) => `<div class="post-item ${p.id === selectedPost ? "sel" : ""}" data-pick="${p.id}"><div class="ttl">${esc(p.title)}</div><div class="row small" style="margin-top:6px">${tag(p.status)}<span class="muted">${p.score}/100</span><span style="flex:1"></span><span class="muted">#${p.id}</span></div></div>`).join("");
  $$("[data-pick]").forEach((x) => (x.onclick = () => { selectedPost = Number(x.dataset.pick); loadPosts(); }));
  if (selectedPost != null) renderDetail($("#post-detail"), await invoke("post_detail", { id: selectedPost }));
}
$$("#post-filter button").forEach((b) => (b.onclick = () => {
  postFilter = b.dataset.f;
  $$("#post-filter button").forEach((x) => x.classList.toggle("on", x === b));
  selectedPost = null;
  loadPosts();
}));

function photos(imgs) {
  if (!imgs?.length) return "";
  return `<div class="photos"><img src="${imgs[0]}" alt="Ảnh minh hoạ">${imgs.length > 1 ? `<div class="rest">${imgs.slice(1, 4).map((u) => `<img src="${u}" alt="">`).join("")}</div>` : ""}</div>`;
}

function feedCard(d) {
  const name = pageName();
  return `<div class="card feed"><div class="fh"><div class="avatar">${UI.fb?.picture ? `<img src="${esc(UI.fb.picture)}" alt="">` : esc(name[0])}</div><div><b>${esc(name)}</b><div class="muted small">${d.published_at ? "Đăng lúc " + esc(d.published_at) : "Chưa đăng"}</div></div></div><div class="body">${esc(d.body)}</div>${photos(d.images)}</div>`;
}

function renderDetail(el, d) {
  const editable = d.status === "draft" || d.status === "pending" || d.status === "low";
  const queued = d.status === "approved";
  const canPost = hasFB() && !UI.fb?.issue;
  el.innerHTML = `
    <h2 style="margin:0 0 8px;font-size:20px">${esc(d.title)}</h2>
    <div class="row">${tag(d.status)}<span class="tag ${d.score >= CFG.page.min_score ? "ok" : "warn"}">★ ${d.score}/100</span>${d.score_log && d.score_log.includes("→") ? `<span class="muted small">Viết lại theo góp ý: ${esc(d.score_log)}</span>` : ""}</div>
    <div class="muted small" style="margin:6px 0 14px">#${d.id} · tạo lúc ${esc(d.created)}${d.llm ? " · viết bởi " + esc(d.llm) : ""}</div>
    ${queued ? `<div class="row" style="margin-bottom:10px"><b style="color:var(--success)">${d.slot ? "Sẽ đăng lúc " + esc(d.slot) : "Đang trong hàng chờ đăng"}</b><button class="btn" data-act="publish" data-needs-idle ${canPost ? "" : "disabled"}>Đăng ngay</button><button class="btn danger" data-act="reject" data-needs-idle>Bỏ khỏi hàng chờ</button></div>` : ""}
    ${editable ? `<div class="row" style="margin-bottom:8px">
        ${CFG.page.batch_mode ? `<button class="btn primary" data-act="approve" data-needs-idle>Duyệt (đăng theo lịch)</button>` : ""}
        <button class="btn ${CFG.page.batch_mode ? "" : "primary"}" data-act="publish" data-needs-idle ${canPost ? "" : "disabled"} title="${esc(UI.fb?.issue || (hasFB() ? "Đăng ngay bài này" : "Chưa kết nối Facebook Page"))}">${CFG.page.batch_mode ? "Đăng ngay" : "Đăng lên Facebook"}</button>
        <button class="btn" data-act="send" data-needs-idle ${hasTG() ? "" : "disabled"}>Gửi duyệt Telegram</button></div>` : ""}
    <div class="row" style="margin-bottom:16px">
      ${d.status === "published" && d.fb_id ? `<button class="btn" data-url="https://www.facebook.com/${esc(d.fb_id)}">Xem trên Facebook ↗</button>` : ""}
      <button class="btn" data-copy>Sao chép</button>
      ${d.image_paths?.length ? `<button class="btn" data-reveal="${esc(d.image_paths[0])}">Mở ảnh (${d.image_paths.length})</button>` : ""}
      ${editable ? `<button class="btn" data-act="reimage" data-needs-idle title="Lấy lại ảnh từ nguồn, bỏ ảnh trùng, đóng watermark mới">Làm lại ảnh</button>` : ""}
      <span style="flex:1"></span>
      ${editable ? `<button class="btn danger" data-act="reject" data-needs-idle>Bỏ bài</button>` : ""}
    </div>
    ${feedCard(d)}
    ${d.sources?.length ? `<h3 style="font-size:15px">Nguồn</h3>` + d.sources.map((s) => `<div><a href="#" data-url="${esc(s)}">${esc(s)}</a></div>`).join("") : ""}`;
  $$("[data-act]", el).forEach((b) => (b.onclick = async () => {
    const a = b.dataset.act;
    if (a === "publish" && !(await modal({ title: "Đăng ngay?", text: `Đăng bài #${d.id} lên ${pageName()}? Bài sẽ hiện công khai.`, ok: "Đăng" }))) return;
    await call("post_action", { id: d.id, action: a }, (m) => m);
    if (el.id === "post-detail") loadPosts();
    else renderDetail(el, await invoke("post_detail", { id: d.id }));
  }));
  $$("[data-url]", el).forEach((b) => (b.onclick = (e) => { e.preventDefault(); T.opener.openUrl(b.dataset.url); }));
  $$("[data-reveal]", el).forEach((b) => (b.onclick = () => T.opener.revealItemInDir(b.dataset.reveal)));
  $$("[data-copy]", el).forEach((b) => (b.onclick = async () => { await navigator.clipboard.writeText(d.body); b.textContent = "Đã chép ✓"; }));
  renderBusy();
}

// ---------------- Tác vụ ----------------
async function dryRun() {
  go("preview");
  $("#pv-out").innerHTML = `<div class="card row"><div class="spin"></div>AI đang chọn đề, đọc nguồn, lấy ảnh, viết và chấm điểm…</div>`;
  try {
    const id = await call("dry_run", {}, "Đã tạo bài thử");
    renderDetail($("#pv-out"), await invoke("post_detail", { id }));
  } catch (e) {
    $("#pv-out").innerHTML = `<div class="card" style="color:var(--brand-text)">Lỗi: ${esc(e)}</div>`;
  }
  loadRecent();
}
// Hộp hỏi riêng (prompt()/confirm() của trình duyệt không chạy trong webview Tauri trên Mac)
function modal({ title, text = "", input = null, ok = "OK", cancel = "Huỷ" }) {
  return new Promise((resolve) => {
    const bg = document.createElement("div");
    bg.style.cssText = "position:fixed;inset:0;background:rgba(0,0,0,.5);display:flex;align-items:center;justify-content:center;z-index:999";
    bg.innerHTML = `<div class="card" role="dialog" aria-modal="true" style="width:420px;max-width:90vw;margin:0">
      <h3 style="margin-top:0">${esc(title)}</h3>${text ? `<div class="muted" style="margin-bottom:12px;white-space:pre-wrap">${esc(text)}</div>` : ""}
      ${input ? `<input type="${input.type || "text"}" id="modal-in" value="${esc(input.value ?? "")}" placeholder="${esc(input.placeholder || "")}" min="1" max="20" style="width:100%;padding:8px;border:1px solid var(--border);border-radius:6px;background:var(--bg);margin-bottom:12px">` : ""}
      <div class="row" style="justify-content:flex-end">${cancel ? `<button class="btn" data-m="0">${esc(cancel)}</button>` : ""}<button class="btn primary" data-m="1">${esc(ok)}</button></div></div>`;
    const done = (v) => { bg.remove(); document.removeEventListener("keydown", key); resolve(v); };
    const val = () => (input ? $("#modal-in", bg).value : true);
    const key = (e) => { if (e.key === "Escape") done(null); if (e.key === "Enter") done(val()); };
    document.addEventListener("keydown", key);
    bg.onclick = (e) => { if (e.target === bg) done(null); };
    $('[data-m="0"]', bg) && ($('[data-m="0"]', bg).onclick = () => done(null));
    $('[data-m="1"]', bg).onclick = () => done(val());
    document.body.appendChild(bg);
    (input ? $("#modal-in", bg) : $('[data-m="1"]', bg)).focus();
  });
}
async function batchNow() {
  const n = await modal({
    title: "Viết lô ngay",
    text: `Viết bao nhiêu bài? Để trống = đủ cho các lượt sắp tới (${CFG.page.posts_per_day} bài/ngày). Mỗi bài thường 1–5 phút.`,
    input: { type: "number", placeholder: "Để trống = theo cài đặt" },
    ok: "Bắt đầu viết",
  });
  if (n === null) return;
  await call("run_batch", { count: String(n).trim() ? Number(n) : null }, (r) => `Đã viết ${r} bài và gửi duyệt`);
  loadRecent();
}
async function checkConn() {
  go("log");
  const rows = await call("check");
  toast(rows.map((r) => `${r.ok ? "✓" : "✕"} ${r.name}`).join("  "));
}
$("#t-dry").onclick = dryRun;
$("#pv-dry").onclick = dryRun;
$("#t-batch").onclick = batchNow;
$("#t-check").onclick = checkConn;
$("#pv-img").onclick = async () => {
  const url = await call("preview_image");
  $("#pv-out").innerHTML = `<div class="card"><img src="${url}" style="max-width:360px;border-radius:6px" alt="Ảnh tự tạo mẫu"></div>`;
};
$("#btn-run").onclick = async () => {
  if (STATUS.running) await call("stop_daemon", {}, "Đã dừng");
  else await call("start_daemon", {}, "Đã bắt đầu chạy");
};
$("#busy-cancel").onclick = () => call("cancel_task", {}, "Đã huỷ");

// ---------------- Nhật ký ----------------
async function pollLogs() {
  const r = await invoke("logs", { since: logNext });
  if (r.lines.length) {
    const pre = $("#log");
    const atBottom = pre.scrollTop + pre.clientHeight >= pre.scrollHeight - 20;
    pre.textContent += r.lines.join("\n") + "\n";
    if (pre.textContent.length > 300000) pre.textContent = pre.textContent.slice(-200000);
    if (atBottom) pre.scrollTop = pre.scrollHeight;
  }
  logNext = r.next;
}
$("#log-copy").onclick = () => navigator.clipboard.writeText($("#log").textContent).then(() => toast("Đã chép nhật ký"));
$("#log-dir").onclick = () => T.opener.openPath(DATA_DIR);
$("#log-clear").onclick = async () => { await invoke("clear_logs"); $("#log").textContent = ""; };

// ---------------- Cài đặt ----------------
const PROVIDERS = [
  { name: "Gemini", base: "https://generativelanguage.googleapis.com/v1beta/openai", key: true, hint: "Miễn phí: aistudio.google.com → Get API key" },
  { name: "Groq", base: "https://api.groq.com/openai/v1", key: true, hint: "Miễn phí: console.groq.com → API Keys" },
  { name: "OpenRouter", base: "https://openrouter.ai/api/v1", key: true, hint: "Miễn phí (model :free): openrouter.ai/keys" },
  { name: "LM Studio", base: "http://localhost:1234/v1", key: false, hint: "Model chạy trên máy (offline, không giới hạn). App tự nạp/nhả RAM." },
  { name: "Ollama", base: "http://localhost:11434/v1", key: false, hint: "Model chạy trên máy qua Ollama" },
];
const prov = (name) => (CFG.llm || []).find((p) => p.name === name);
function setProv(name, entry) {
  const map = Object.fromEntries((CFG.llm || []).map((p) => [p.name, p]));
  if (entry) map[name] = entry; else delete map[name];
  // giữ thứ tự ưu tiên: miễn phí trên mạng → máy → khác
  const order = PROVIDERS.map((p) => p.name);
  CFG.llm = Object.values(map).sort((a, b) => (order.indexOf(a.name) + 99) % 99 - (order.indexOf(b.name) + 99) % 99);
}

const get = (path) => path.split(".").reduce((o, k) => o?.[k], CFG);
function set(path, v) {
  const ks = path.split(".");
  const last = ks.pop();
  ks.reduce((o, k) => o[k], CFG)[last] = v;
}

let saveTimer;
// Lưu ngay nếu còn thay đổi đang chờ — gọi trước khi đọc lại cài đặt từ file, nếu không thay đổi vừa làm bị ghi đè
async function flushSave() {
  if (!saveTimer) return;
  clearTimeout(saveTimer);
  saveTimer = null;
  try { await invoke("save_settings", { config: CFG }); } catch (e) { toast("Không lưu được: " + e); }
}
async function loadSettings() {
  await flushSave();
  return invoke("get_settings");
}
function saveSoon() {
  clearTimeout(saveTimer);
  saveTimer = setTimeout(async () => {
    saveTimer = null;
    try { await invoke("save_settings", { config: CFG }); } catch (e) { toast("Không lưu được: " + e); }
  }, 500);
}

function field(f) {
  const id = "f-" + f.k.replace(/\W/g, "_");
  let v = get(f.k);
  let input;
  switch (f.t) {
    case "check": input = `<input type="checkbox" id="${id}" ${v ? "checked" : ""}>`; break;
    case "select": input = `<select id="${id}">${f.opts.map(([val, l]) => `<option value="${val}" ${String(v) === String(val) ? "selected" : ""}>${l}</option>`).join("")}</select>`; break;
    case "lines": input = `<textarea id="${id}">${esc((v || []).join("\n"))}</textarea>`; break;
    case "csv": input = `<input type="text" id="${id}" value="${esc((v || []).join(", "))}" placeholder="${esc(f.ph || "")}">`; break;
    case "area": input = `<textarea class="prose" id="${id}">${esc(v)}</textarea>`; break;
    case "range": input = `<input type="range" id="${id}" min="${f.min}" max="${f.max}" step="${f.step}" value="${v}">`; break;
    default: input = `<input type="${f.t || "text"}" id="${id}" value="${esc(v ?? "")}" placeholder="${esc(f.ph || "")}" ${f.min != null ? `min="${f.min}" max="${f.max}"` : ""}>`;
  }
  return `<div class="field"><label for="${id}">${f.l}</label>${input}${f.h ? `<div class="help">${f.h}</div>` : ""}</div>`;
}
function bindField(f) {
  const el = $("#f-" + f.k.replace(/\W/g, "_"));
  if (!el) return;
  el.addEventListener(f.t === "check" || f.t === "select" ? "change" : "input", () => {
    let v;
    if (f.t === "check") v = el.checked;
    else if (f.t === "number" || f.t === "range") v = Number(el.value);
    else if (f.t === "lines") v = el.value.split("\n").map((x) => x.trim()).filter(Boolean);
    else if (f.t === "csv") v = el.value.split(",").map((x) => x.trim()).filter(Boolean);
    else v = el.value;
    if (f.k === "telegram.chat_id") v = Number(v) || 0;
    set(f.k, v);
    saveSoon();
    if (f.t === "check" || f.t === "select") renderSettings();
  });
}

const SAMPLE_IT = `‼️ 25 năm kinh nghiệm trong ngành IT vẫn bị sa thải, nam kỹ sư Big Tech tiết lộ cái giá của việc dành cả thanh xuân cho công việc! 💀

Một kỹ sư phần mềm ngoài 40 tuổi đã thu hút hơn 1,4 triệu lượt xem khi chia sẻ câu chuyện mất việc sau 25 năm làm trong ngành công nghệ.

Câu chuyện này cũng là lời nhắc cho những ai đang học và làm IT:
→ 25 năm kinh nghiệm không đảm bảo bạn có một công việc ổn định.
→ Lương cao không đồng nghĩa với an toàn tài chính.

Nếu ngày mai công ty thông báo sa thải, ngoài kinh nghiệm và một bản CV, bạn còn có gì để bắt đầu lại?`;
const SAMPLE_TOOL = `Ảnh chụp giấy tờ bị nghiêng, méo vẫn chuyển được thành văn bản cho AI đọc, bằng một repo hơn 86.000 sao trên GitHub.

MinerU của nhóm OpenDataLab chuyển PDF, ảnh scan và file Office sang văn bản gọn gàng, dành cho ai hay đưa tài liệu nhiều bảng, nhiều công thức cho AI và chịu gõ vài dòng lệnh để cài.

~ Đọc PDF, ảnh scan, Word, Excel, PowerPoint
~ Lấy được cả bảng, công thức và hình vẽ
~ Mặc định xử lý trên máy, không tự gửi tài liệu đi

Cài trên máy thì miễn phí, chạy được trên Windows, Mac, Linux. README chưa nhắc tới tiếng Việt.`;

async function renderSettings() {
  const s = await loadSettings();
  CFG = s.config; UI = s.ui || {}; DATA_DIR = s.data_dir;
  const examples = await invoke("get_examples");
  let auto = false;
  try { auto = await T.autostart.isEnabled(); } catch {}
  const P = CFG.page;
  const sections = [
    ["✦ AI viết bài", null],
    ["✈ Telegram", [
      { k: "secrets.telegram_bot_token", l: "Bot token", t: "password", ph: "123456789:ABC…", h: "Nhắn @BotFather trên Telegram → /newbot" },
      { k: "telegram.chat_id", l: "Chat ID", t: "text", h: "Bấm Tự lấy rồi nhắn /start cho bot" },
    ]],
    ["▤ Facebook Page", null],
    ["❝ Nội dung page", [
      { k: "page.name", l: "Tên page" },
      { k: "page.niche", l: "Chủ đề", t: "area" },
      { k: "page.voice", l: "Giọng văn", t: "area" },
      { k: "page.language", l: "Ngôn ngữ" },
      { k: "page.post_length", l: "Độ dài bài" },
      { k: "page.signature", l: "Chữ ký giữa bài", ph: `Fb ${pageName()}.`, h: "Chèn giữa bài để khó bị copy mà không ghi nguồn. Để trống nếu không cần." },
      { k: "page.break_links", l: "Ngắt link nguồn (www. youtube. com)", t: "check", h: "Facebook giảm tiếp cận bài có link ngoài." },
      { k: "page.hashtags", l: "Thêm hashtag", t: "check" },
    ]],
    ["✎ Văn phong", [
      { k: "models.humanize_pass", l: "Thêm bước biên tập cho tự nhiên", t: "check", h: "AI soát bài theo hướng dẫn chống \"mùi AI\" trước khi chấm. Tốn thêm khoảng 30% lượt gọi." },
    ]],
    ["▣ Ảnh bài đăng", [
      { k: "image.mode", l: "Nguồn ảnh", t: "select", opts: [["source", "Ảnh thật từ bài nguồn"], ["card", "Ảnh tự tạo"]] },
      { k: "image.max_images", l: "Tối đa ảnh mỗi bài", t: "number", min: 1, max: 6 },
      { k: "image.readme_screenshot", l: "Repo GitHub: chụp README trong khung cửa sổ", t: "check", h: "Dùng Chrome/Edge có sẵn trên máy, chạy ngầm." },
      { k: "image.watermark_text", l: "Watermark trái dưới", ph: "@tenpage" },
      { k: "image.watermark_right", l: "Watermark phải dưới", ph: `Fb ${pageName()}` },
      { k: "image.watermark_tile", l: "Phủ chữ mờ khắp ảnh", t: "check" },
      { k: "image.watermark_opacity", l: "Độ đậm lớp phủ", t: "range", min: 0.2, max: 1, step: 0.05 },
      { k: "image.template", l: "Mẫu ảnh tự tạo", t: "select", opts: [["dark", "Tối"], ["light", "Sáng"], ["bold", "Nổi bật"]] },
    ]],
    ["🗓 Lịch và duyệt", [
      { k: "page.schedule_mode", l: "Kiểu lịch", t: "select", opts: [["random", "Ngẫu nhiên mỗi ngày"], ["fixed", "Giờ cố định"]] },
      ...(P.schedule_mode === "fixed"
        ? [{ k: "page.post_times", l: "Giờ đăng", t: "csv", ph: "07:30, 12:00, 20:30" }]
        : [
            { k: "page.posts_per_day", l: "Số bài mỗi ngày", t: "number", min: 1, max: 10 },
            { k: "page.window_start", l: "Đăng sớm nhất", t: "time" },
            { k: "page.window_end", l: "Đăng muộn nhất", t: "time" },
            { k: "page.min_gap_minutes", l: "Cách nhau tối thiểu (phút)", t: "number", min: 30, max: 240, h: "Mỗi ngày app tự bốc giờ mới, lẻ phút, không lặp lại." },
          ]),
      { k: "page.batch_mode", l: "Viết theo lô cho ngày hôm sau", t: "check" },
      ...(P.batch_mode ? [{ k: "page.batch_time", l: "Giờ viết lô", t: "time", h: `Tới giờ này app viết đủ bài theo số bài mỗi ngày (trừ bài còn tồn), gửi cả lô qua Telegram. Bài duyệt vào hàng chờ, tự đăng ở khung giờ kế tiếp.` }] : []),
      { k: "page.auto_publish", l: P.batch_mode ? "Tự duyệt bài đủ điểm" : "Tự đăng không chờ duyệt", t: "check" },
      { k: "page.min_score", l: "Điểm tối thiểu", t: "number", min: 50, max: 100 },
      { k: "page.max_rounds", l: "Số vòng viết lại tối đa", t: "number", min: 1, max: 5 },
    ]],
    ["↗ Nguồn tin", [
      { k: "sources.github_trending", l: "Lấy repo từ GitHub Trending", t: "check" },
      { k: "sources.prioritize_trending", l: "Ưu tiên repo trending trước", t: "check", h: "Hết repo mới hoặc không hợp chủ đề page thì mới lấy báo, RSS, Hacker News." },
      { k: "sources.trending_since", l: "Trending theo", t: "select", opts: [["daily", "Hôm nay"], ["weekly", "Tuần này"], ["monthly", "Tháng này"]] },
      { k: "sources.trending_languages", l: "Chỉ lấy ngôn ngữ", t: "csv", ph: "Trống = mọi ngôn ngữ. Ví dụ: python, typescript" },
      { k: "sources.rss", l: "RSS (mỗi dòng 1 link)", t: "lines" },
      { k: "sources.hackernews_top", l: "Hacker News: số tin", t: "number", min: 0, max: 100 },
      { k: "sources.github_new_repos", l: "Repo GitHub mới", t: "number", min: 0, max: 50 },
      { k: "secrets.github_token", l: "GitHub token", t: "password", ph: "Không bắt buộc" },
    ]],
    ["⟳ Cập nhật", []],
    ["⚙ Nâng cao", [
      { k: "models.writer", l: "Model Claude (khi dùng Claude)", t: "select", opts: [["claude-opus-5-5", "claude-opus-5-5"], ["claude-sonnet-5-5", "claude-sonnet-5-5"], ["claude-haiku-5-5", "claude-haiku-5-5"]] },
      { k: "models.research_with_web_fetch", l: "Trang chặn đọc thì nhờ Claude đọc", t: "check" },
      { k: "image.browser_path", l: "Đường dẫn Chrome/Edge", ph: "Trống = tự tìm" },
      { k: "facebook.graph_version", l: "Graph API version" },
    ]],
  ];
  const fieldsAll = [];
  let html = "";
  for (const [title, fields] of sections) {
    html += `<h2>${title}</h2><div class="card" id="sec-${title.slice(2, 6)}">`;
    if (title.includes("AI viết bài")) html += aiSection();
    else if (title.includes("Facebook")) html += fbSection();
    else {
      html += fields.map(field).join("");
      fieldsAll.push(...fields);
      if (title.includes("Telegram")) html += `<div class="field"><span></span><button class="btn" id="tg-get" ${CFG.secrets.telegram_bot_token ? "" : "disabled"}>Tự lấy chat_id</button></div>`;
      if (title.includes("Văn phong")) html += `<div class="field"><label for="ex">Bài mẫu của page</label><textarea class="prose" id="ex">${esc(examples)}</textarea><div class="help">Dán 3–5 bài muốn học giọng, cách nhau bằng dòng ---. AI chỉ học văn phong, không chép nội dung. <button class="linkbtn" id="ex-it">+ mẫu tin IT</button> · <button class="linkbtn" id="ex-tool">+ mẫu giới thiệu repo</button></div></div>`;
      if (title.includes("Ảnh")) html += `<div class="field"><label>Logo</label><div class="row"><span class="muted">${esc(CFG.image.logo_path ? CFG.image.logo_path.split(/[\\/]/).pop() : "Chưa chọn")}</span><button class="btn" id="logo-pick">Chọn…</button>${CFG.image.logo_path ? `<button class="btn danger" id="logo-clear">Bỏ</button>` : ""}<button class="btn" id="img-preview">Xem ảnh tự tạo mẫu</button></div></div>`;
      if (title.includes("Cập nhật")) html += `<div class="field"><label>Phiên bản</label><div class="row"><b id="app-ver">…</b><button class="btn" id="upd-check">Kiểm tra cập nhật</button><button class="btn primary" id="upd-now" style="display:none">Cập nhật ngay</button></div><div class="help">App tự kiểm tra mỗi lần mở. Bản mới được ký số, app chỉ cài bản có chữ ký đúng.</div></div>`;
      if (title.includes("Lịch")) html += `<div class="field"><label for="autostart">Mở PagePilot khi đăng nhập máy</label><input type="checkbox" id="autostart" ${auto ? "checked" : ""}></div>`;
    }
    html += `</div>`;
  }
  $("#settings").innerHTML = html;
  fieldsAll.forEach(bindField);
  bindAI();
  bindFB();
  $("#tg-get") && ($("#tg-get").onclick = async () => {
    toast("Mở Telegram và nhắn /start cho bot của bạn…");
    const r = await call("tg_chat_id", {}, (r) => `Đã lấy chat_id của ${r.name}`);
    CFG.telegram.chat_id = r.id;
    await invoke("save_settings", { config: CFG });
    renderSettings();
  });
  let exTimer;
  $("#ex").oninput = () => { clearTimeout(exTimer); exTimer = setTimeout(() => invoke("save_examples", { text: $("#ex").value }), 600); };
  const addEx = (t) => { const cur = $("#ex").value.trim(); $("#ex").value = cur ? cur + "\n\n---\n\n" + t : t; $("#ex").oninput(); };
  $("#ex-it").onclick = () => addEx(SAMPLE_IT);
  $("#ex-tool").onclick = () => addEx(SAMPLE_TOOL);
  $("#logo-pick").onclick = async () => {
    const path = await T.dialog.open({ multiple: false, filters: [{ name: "Ảnh", extensions: ["png", "jpg", "jpeg"] }] });
    if (!path) return;
    CFG.image.logo_path = await invoke("set_logo", { path });
    saveSoon(); renderSettings();
  };
  $("#logo-clear") && ($("#logo-clear").onclick = () => { CFG.image.logo_path = ""; saveSoon(); renderSettings(); });
  $("#img-preview").onclick = async () => { const url = await call("preview_image"); go("preview"); $("#pv-out").innerHTML = `<div class="card"><img src="${url}" style="max-width:360px;border-radius:6px" alt="Ảnh mẫu"></div>`; };
  T.app.getVersion().then((v) => ($("#app-ver").textContent = v));
  $("#upd-check").onclick = async () => { const u = await checkUpdate(true); $("#upd-now").style.display = u ? "" : "none"; };
  $("#upd-now").onclick = installUpdate;
  $("#autostart").onchange = async (e) => { try { e.target.checked ? await T.autostart.enable() : await T.autostart.disable(); toast(e.target.checked ? "Sẽ tự mở khi đăng nhập" : "Đã tắt tự mở"); } catch (x) { toast("Lỗi: " + x); } };
}

function aiSection() {
  return `<div class="field"><label for="local-first">Ưu tiên AI trên máy trước</label><input type="checkbox" id="local-first" ${CFG.models.local_first !== false ? "checked" : ""}><div class="help">Dùng LM Studio / Ollama trước (miễn phí, không giới hạn, chậm hơn). Máy không chạy được thì mới sang Gemini, Groq, OpenRouter, cuối cùng là Claude.</div></div>
    <div class="help" style="padding:10px 0">Các nhà online thử lần lượt từ trên xuống. Nhà nào hết lượt miễn phí trong ngày thì tự chuyển nhà kế tiếp, cuối cùng mới dùng Claude (trả phí).</div>` +
    PROVIDERS.map((p) => {
      const e = prov(p.name);
      const id = "pv-" + p.name.replace(/\W/g, "");
      return p.key
        ? `<div class="field"><label for="${id}">${p.name}</label><input type="password" id="${id}" data-prov="${p.name}" value="${esc(e?.api_key || "")}" placeholder="${esc(p.hint)}"></div>`
        : `<div class="field"><label for="${id}">${p.name} trên máy</label><div class="row"><input type="checkbox" id="${id}" data-prov="${p.name}" ${e ? "checked" : ""}><span class="muted small">${esc(p.hint)}</span></div></div>`;
    }).join("") +
    `<div class="field"><label for="claude-key">Claude API key</label><input type="password" id="claude-key" value="${esc(CFG.secrets.anthropic_api_key)}" placeholder="sk-ant-… (tuỳ chọn, trả phí)"></div>
     <div class="field"><label for="claude-use">Dùng Claude khi các nhà miễn phí lỗi hoặc hết lượt</label><input type="checkbox" id="claude-use" ${CFG.models.use_claude ? "checked" : ""}></div>
     <div class="field"><span></span><div class="row"><button class="btn" id="ai-test" ${hasAI() ? "" : "disabled"}>Kiểm tra AI</button>${hasAI() ? "" : `<span class="help err" style="margin:0">Cần ít nhất 1 nguồn AI để viết bài</span>`}</div></div>`;
}
function bindAI() {
  $$("[data-prov]").forEach((el) => {
    const p = PROVIDERS.find((x) => x.name === el.dataset.prov);
    el.addEventListener(p.key ? "input" : "change", () => {
      if (p.key) setProv(p.name, el.value.trim() ? { name: p.name, base_url: p.base, api_key: el.value.trim(), model: prov(p.name)?.model || "auto", enabled: true } : null);
      else setProv(p.name, el.checked ? { name: p.name, base_url: p.base, api_key: "", model: "auto", enabled: true } : null);
      saveSoon();
      if (!p.key) renderSettings();
    });
  });
  $("#claude-key").oninput = (e) => { CFG.secrets.anthropic_api_key = e.target.value.trim(); saveSoon(); };
  $("#claude-use").onchange = (e) => { CFG.models.use_claude = e.target.checked; saveSoon(); };
  $("#local-first").onchange = (e) => { CFG.models.local_first = e.target.checked; saveSoon(); };
  $("#ai-test").onclick = async () => {
    const rows = await call("llm_test");
    await modal({ title: "Kiểm tra AI", text: rows.map((r) => `${r.name}: ${r.detail}`).join("\n"), ok: "Đóng", cancel: "" });
  };
}

function fbSection() {
  const pages = UI.fb_pages || [];
  return `${UI.fb?.name ? `<div class="field"><label>Page đang dùng</label><div class="row"><div class="avatar">${UI.fb.picture ? `<img src="${esc(UI.fb.picture)}" alt="">` : esc(UI.fb.name[0])}</div><b>${esc(UI.fb.name)}</b><button class="btn" id="fb-refresh">Làm mới</button></div></div>` : ""}
    ${UI.fb?.issue ? `<div class="field"><span></span><div class="help err" style="margin:0">⚠ ${esc(UI.fb.issue)}</div></div>` : ""}
    ${pages.length > 1 ? `<div class="field"><label for="fb-pick">Chọn page</label><select id="fb-pick">${pages.map((p) => `<option value="${esc(p.id)}" ${p.id === CFG.facebook.page_id ? "selected" : ""}>${esc(p.name)}</option>`).join("")}</select></div>` : ""}
    <details ${pages.length ? "" : "open"}><summary>${pages.length ? "Lấy lại danh sách page" : "Kết nối bằng Meta app (khuyên dùng)"}</summary>
      <div class="field"><label for="fb-app">App ID</label><input type="text" id="fb-app" value="${esc(CFG.facebook.app_id || "")}" placeholder="Trong App settings → Basic"></div>
      <div class="field"><label for="fb-secret">App Secret</label><input type="password" id="fb-secret" value="${esc(CFG.secrets.facebook_app_secret || "")}" placeholder="Trong App settings → Basic"></div>
      <div class="field"><label for="fb-user">User token</label><input type="password" id="fb-user" placeholder="Từ Graph API Explorer"></div>
      <div class="field"><span></span><div><button class="btn primary" id="fb-go">Lấy danh sách page</button><div class="help" style="margin-top:6px">Cấp quyền pages_show_list, pages_manage_posts, pages_read_engagement (+ business_management nếu Page thuộc Business portfolio). Nhớ chuyển Meta app sang Live.</div></div></div>
    </details>
    <details><summary>Nhập tay Page ID và token</summary>
      ${field({ k: "facebook.page_id", l: "Page ID", ph: "Dãy số ID của page" })}
      ${field({ k: "secrets.facebook_page_token", l: "Page token", t: "password", ph: "EAA…" })}
    </details>`;
}
function bindFB() {
  bindField({ k: "facebook.page_id" });
  bindField({ k: "secrets.facebook_page_token", t: "password" });
  const usePage = async (p) => {
    CFG.facebook.page_id = p.id;
    CFG.secrets.facebook_page_token = p.token;
    if (!CFG.image.watermark_right) CFG.image.watermark_right = "Fb " + p.name;
    await invoke("save_settings", { config: CFG });
    await invoke("fb_page_info");
    renderSettings();
  };
  $("#fb-go").onclick = async () => {
    const appId = $("#fb-app").value.trim(), appSecret = $("#fb-secret").value.trim(), userToken = $("#fb-user").value.trim();
    const miss = [!appId && "App ID", !appSecret && "App Secret", !userToken && "User token"].filter(Boolean);
    if (miss.length) return toast("Còn thiếu: " + miss.join(", "));
    // nhớ App ID / App Secret cho lần sau
    CFG.facebook.app_id = appId;
    CFG.secrets.facebook_app_secret = appSecret;
    await invoke("save_settings", { config: CFG });
    const pages = await call("fb_pages", { appId, appSecret, userToken }, (r) => `Tìm thấy ${r.length} page`);
    await usePage(pages.find((p) => p.id === CFG.facebook.page_id) || pages[0]);
  };
  $("#fb-pick") && ($("#fb-pick").onchange = (e) => usePage((UI.fb_pages || []).find((p) => p.id === e.target.value)));
  $("#fb-refresh") && ($("#fb-refresh").onclick = async () => { await call("fb_page_info", {}, "Đã làm mới"); renderSettings(); });
}

// ---------------- Chăm khách ----------------
const KB_TEMPLATE = `# Về chủ page
(Bạn là ai, làm nghề gì, ở đâu — AI dùng khi có người hỏi "admin là ai")

# Page chia sẻ gì
(Chủ đề chính, ai nên theo dõi)

# Liên hệ
(Email/Zalo nếu muốn công khai; hợp tác thì AI luôn chuyển cho bạn)

# Câu hay được hỏi
- Hỏi: …  Đáp: …
`;
const CARE_STATUS = {
  auto: ["AI đã trả lời", "ok"],
  escalated: ["Chờ bạn trả lời", "warn"],
  approved: ["Đã gửi câu AI", "ok"],
  manual: ["Bạn đã trả lời", "info"],
  skipped: ["Không cần trả lời", "neutral"],
  ignored: ["Đã bỏ qua", "neutral"],
};
async function renderCare() {
  const s = await loadSettings();
  CFG = s.config;
  const A = CFG.assistant;
  let data = { knowledge: "", interactions: [] };
  try { data = await invoke("assistant_data"); } catch (e) { toast("Lỗi: " + e); }
  const miss = data.missing || [];
  const chk = (k, l, h) => `<div class="field"><label for="a-${k}">${l}</label><input type="checkbox" id="a-${k}" data-a="${k}" ${A[k] ? "checked" : ""}>${h ? `<div class="help">${h}</div>` : ""}</div>`;
  const num = (k, l, h) => `<div class="field"><label for="a-${k}">${l}</label><input type="number" id="a-${k}" data-a="${k}" value="${A[k]}">${h ? `<div class="help">${h}</div>` : ""}</div>`;
  $("#care").innerHTML = `
    ${miss.length ? `<div class="card" style="border-color:var(--warning)"><b style="color:var(--warning)">⚠ Token Facebook còn thiếu quyền: ${esc(miss.join(", "))}</b>
      <div class="muted" style="margin-top:6px">Vào Meta app → Use cases → thêm "Engage with customers on Messenger from Meta" và cấp các quyền trên, chuyển app sang Live, tạo lại user token có đủ quyền rồi bấm "Lấy danh sách page" trong Cài đặt.</div></div>` : ""}
    <div class="card"><h3>Bật trợ lý</h3>
      ${chk("enabled", "Bật chăm khách", "Chạy cùng nút Bắt đầu chạy. Đổi xong bấm Dừng rồi Bắt đầu chạy lại để áp dụng.")}
      ${chk("messages", "Trả lời tin nhắn Messenger", "Chỉ trả lời trong 24 giờ kể từ tin khách gửi (quy định Meta).")}
      ${chk("comments", "Trả lời bình luận dưới bài của Page")}
      ${chk("private_reply", "Nhắn riêng khi người bình luận cần hướng dẫn dài", "Facebook cho nhắn riêng 1 lần cho mỗi bình luận.")}
      ${chk("like_comments", "Bấm thích bình luận đã trả lời")}
      ${num("poll_seconds", "Kiểm tra tin mới mỗi (giây)", "Khoảng 30–60 giây là vừa.")}
      ${num("pause_hours_after_human", "Bạn tự trả lời thì AI tạm ngừng ở cuộc đó (giờ)")}
      ${num("comment_days", "Chỉ trả lời bình luận ở bài đăng trong (ngày)")}
      <div class="field"><label for="a-kw">Luôn chuyển cho bạn khi có từ</label><input type="text" id="a-kw" value="${esc((A.escalate_keywords || []).join(", "))}"><div class="help">Cách nhau dấu phẩy.</div></div>
      <div class="field"><label for="a-hold">Tin nhắn chờ khi chuyển cho bạn</label><input type="text" id="a-hold" value="${esc(A.holding_message)}" placeholder="Trống = không gửi"></div>
    </div>
    <div class="card"><div class="row between"><h3 style="margin:0">Giới thiệu thêm về bạn / page <span class="muted small">(không bắt buộc)</span></h3>${data.knowledge.trim() ? "" : `<button class="btn" id="kb-tpl">Chèn mẫu</button>`}</div>
      <div class="muted small" style="margin:6px 0 10px">Bình luận: AI tự đọc bài đăng và nguồn gốc bài (link, tư liệu lúc viết) để trả lời. Phần này chỉ để AI biết thêm về bạn khi có người hỏi về admin, liên hệ… Để trống cũng được.</div>
      <textarea id="kb" style="width:100%;min-height:160px;padding:10px;border:1px solid var(--border);border-radius:6px;background:var(--bg);font:13px/1.5 inherit">${esc(data.knowledge)}</textarea>
    </div>
    <div class="card"><h3>Thử hỏi AI</h3>
      <div class="row"><select id="t-kind" style="padding:6px;border:1px solid var(--border);border-radius:6px;background:var(--bg)"><option value="comment">Bình luận</option><option value="message">Tin nhắn</option></select><select id="t-post" style="padding:6px;border:1px solid var(--border);border-radius:6px;background:var(--bg);max-width:260px"></select>
      <input type="text" id="t-q" placeholder="Ví dụ: cái này cài trên Windows được không ad?" style="flex:1;padding:6px 8px;border:1px solid var(--border);border-radius:6px;background:var(--bg)">
      <button class="btn primary" id="t-go">Hỏi</button></div>
      <div id="t-out" style="margin-top:10px"></div>
    </div>
    <div class="card"><h3>Lịch sử chăm khách</h3><div id="care-list"></div></div>`;
  // ràng buộc cài đặt
  $$("[data-a]").forEach((el) => el.addEventListener(el.type === "checkbox" ? "change" : "input", () => {
    A[el.dataset.a] = el.type === "checkbox" ? el.checked : Number(el.value);
    saveSoon();
  }));
  $("#a-kw").oninput = (e) => { A.escalate_keywords = e.target.value.split(",").map((x) => x.trim()).filter(Boolean); saveSoon(); };
  $("#a-hold").oninput = (e) => { A.holding_message = e.target.value; saveSoon(); };
  let kbT;
  $("#kb").oninput = () => { clearTimeout(kbT); kbT = setTimeout(() => invoke("save_knowledge", { text: $("#kb").value }), 600); };
  $("#kb-tpl") && ($("#kb-tpl").onclick = () => { $("#kb").value = KB_TEMPLATE; $("#kb").oninput(); });
  const posts = (await invoke("posts", { filter: "all" }).catch(() => [])).filter((p) => p.status !== "rejected");
  $("#t-post").innerHTML = posts.length ? posts.map((p) => `<option value="${p.id}">#${p.id} ${esc(p.title)}</option>`).join("") : `<option value="">(chưa có bài)</option>`;
  $("#t-kind").onchange = () => ($("#t-post").style.display = $("#t-kind").value === "comment" ? "" : "none");
  $("#t-go").onclick = async () => {
    const q = $("#t-q").value.trim();
    if (!q) return;
    $("#t-out").innerHTML = `<div class="row"><div class="spin"></div>AI đang soạn…</div>`;
    try {
      const pid = Number($("#t-post").value) || null;
      const d = await invoke("assistant_test", { question: q, kind: $("#t-kind").value, postId: pid });
      $("#t-out").innerHTML = `<div class="row" style="margin-bottom:6px">${d.confident && d.should_reply ? `<span class="tag ok"><span class="pip"></span>Sẽ tự trả lời</span>` : d.should_reply ? `<span class="tag warn"><span class="pip"></span>Sẽ chuyển cho bạn</span>` : `<span class="tag neutral"><span class="pip"></span>Không trả lời</span>`}<span class="muted small">${esc(d.intent)} · ${esc(d.reason)}</span></div>
        <div class="card" style="margin:0;white-space:pre-wrap">${esc(d.reply || "(trống)")}</div>
        ${d.private_message ? `<div class="muted small" style="margin-top:6px">Nhắn riêng: ${esc(d.private_message)}</div>` : ""}`;
    } catch (e) { $("#t-out").innerHTML = `<span style="color:var(--brand-text)">Lỗi: ${esc(e)}</span>`; }
    refresh();
  };
  renderCareList(data.interactions);
}
function renderCareList(rows) {
  $("#care-list").innerHTML = !rows.length ? `<div class="muted">Chưa có lượt nào. Bật trợ lý rồi bấm Bắt đầu chạy ở Tổng quan.</div>` : rows.map((r) => {
    const [l, c] = CARE_STATUS[r.status] || [r.status, "neutral"];
    return `<div style="padding:10px 0;border-bottom:1px solid var(--border)">
      <div class="row"><span class="tag ${c}"><span class="pip"></span>${l}</span><b>${esc(r.who)}</b><span class="muted small">${r.kind === "comment" ? "bình luận" : "tin nhắn"} · ${esc(r.created)}</span></div>
      <div style="margin:6px 0">«${esc(r.text)}»</div>
      ${r.reply ? `<div class="muted">↳ ${esc(r.reply)}</div>` : ""}
      ${r.status === "escalated" ? `<div class="row" style="margin-top:8px"><button class="btn" data-esc-ok="${r.id}" ${r.reply ? "" : "disabled"}>Gửi câu AI gợi ý</button><input type="text" data-esc-text="${r.id}" placeholder="Hoặc tự gõ câu trả lời…" style="flex:1;padding:6px 8px;border:1px solid var(--border);border-radius:6px;background:var(--bg)"><button class="btn primary" data-esc-send="${r.id}">Gửi</button></div><div class="muted small">Lý do chuyển: ${esc(r.reason)}</div>` : ""}
    </div>`;
  }).join("");
  $$("[data-esc-ok]").forEach((b) => (b.onclick = async () => { await call("answer_interaction", { id: Number(b.dataset.escOk), text: null }, (m) => m); renderCare(); }));
  $$("[data-esc-send]").forEach((b) => (b.onclick = async () => {
    const t = $(`[data-esc-text="${b.dataset.escSend}"]`).value.trim();
    if (!t) return toast("Gõ câu trả lời trước");
    await call("answer_interaction", { id: Number(b.dataset.escSend), text: t }, (m) => m);
    renderCare();
  }));
}

// ---------------- Radar ----------------
async function renderRadar() {
  const s = await loadSettings();
  CFG = s.config;
  const R = CFG.radar;
  const data = await invoke("radar_data");
  $("#radar").innerHTML = `
    <div class="card"><h3>Nguồn theo dõi</h3>
      <div class="field"><label for="r-on">Bật radar</label><input type="checkbox" id="r-on" ${R.enabled ? "checked" : ""}><div class="help">Chạy cùng nút Bắt đầu chạy. Đổi xong bấm Dừng rồi Bắt đầu chạy lại để áp dụng.</div></div>
      <div class="field"><label for="r-int">Kiểm tra mỗi (phút)</label><input type="number" id="r-int" value="${R.interval_minutes}" min="5"></div>
      <div class="field"><label for="r-sum">AI tóm tắt thay đổi của trang web</label><input type="checkbox" id="r-sum" ${R.summarize ? "checked" : ""}></div>
      <div id="r-items" style="margin-top:8px"></div>
      <button class="btn" id="r-add" style="margin-top:8px">+ Thêm nguồn</button>
      <div class="help" style="margin-top:8px">Dán link: RSS (…/feed), trang web (trang giá, trang sản phẩm của đối thủ), repo GitHub (báo bản phát hành mới) hoặc tài khoản GitHub (báo repo mới). Lần đầu chỉ ghi nhận, từ lần sau mới báo cái mới.</div>
    </div>
    <div class="card"><h3>Tin radar gần đây</h3><div id="r-hits"></div></div>`;
  const items = () => {
    $("#r-items").innerHTML = R.items.map((it, i) => `<div class="row" style="margin-bottom:6px">
      <input type="text" data-ri="${i}" data-f="label" value="${esc(it.label)}" placeholder="Tên (vd Đối thủ A)" style="width:180px;padding:6px 8px;border:1px solid var(--border);border-radius:6px;background:var(--bg)">
      <input type="text" data-ri="${i}" data-f="url" value="${esc(it.url)}" placeholder="https://…" style="flex:1;padding:6px 8px;border:1px solid var(--border);border-radius:6px;background:var(--bg)">
      <select data-ri="${i}" data-f="kind" style="padding:6px;border:1px solid var(--border);border-radius:6px;background:var(--bg)">${[["auto", "Tự nhận"], ["rss", "RSS"], ["web", "Trang web"], ["github", "GitHub"]].map(([v, l]) => `<option value="${v}" ${it.kind === v ? "selected" : ""}>${l}</option>`).join("")}</select>
      <button class="btn danger" data-rdel="${i}" aria-label="Xoá nguồn">✕</button></div>`).join("") || `<div class="muted">Chưa có nguồn nào.</div>`;
    $$("[data-ri]").forEach((el) => el.addEventListener(el.tagName === "SELECT" ? "change" : "input", () => { R.items[Number(el.dataset.ri)][el.dataset.f] = el.value; saveSoon(); }));
    $$("[data-rdel]").forEach((b) => (b.onclick = () => { R.items.splice(Number(b.dataset.rdel), 1); saveSoon(); items(); }));
  };
  items();
  $("#r-add").onclick = () => { R.items.push({ label: "", url: "", kind: "auto" }); items(); };
  $("#r-on").onchange = (e) => { R.enabled = e.target.checked; saveSoon(); };
  $("#r-int").oninput = (e) => { R.interval_minutes = Number(e.target.value) || 30; saveSoon(); };
  $("#r-sum").onchange = (e) => { R.summarize = e.target.checked; saveSoon(); };
  $("#r-hits").innerHTML = !data.hits.length ? `<div class="muted">Chưa có tin nào.</div>` : data.hits.map((h) => `<div style="padding:10px 0;border-bottom:1px solid var(--border)">
      <div class="row"><span class="tag info"><span class="pip"></span>${esc(h.label)}</span><span class="muted small">${esc(h.created)}</span><span style="flex:1"></span><button class="btn" data-rw="${h.id}" data-needs-idle>Viết bài từ tin này</button></div>
      <div style="margin:6px 0"><b>${esc(h.title)}</b></div>
      ${h.summary ? `<div class="muted" style="white-space:pre-wrap">${esc(h.summary)}</div>` : ""}
      <a href="#" data-url="${esc(h.url)}" class="small">${esc(h.url)}</a></div>`).join("");
  $$("[data-rw]").forEach((b) => (b.onclick = async () => {
    const id = await call("radar_write", { id: Number(b.dataset.rw) }, "Đã viết bài nháp");
    selectedPost = id; go("posts");
  }));
  $$("#r-hits [data-url]").forEach((a) => (a.onclick = (e) => { e.preventDefault(); T.opener.openUrl(a.dataset.url); }));
}
$("#radar-now").onclick = async () => {
  await call("save_settings", { config: CFG });
  const n = await call("radar_check", {}, (n) => (n ? `Có ${n} tin mới` : "Chưa có gì mới (lần đầu chỉ ghi nhận hiện trạng)"));
  renderRadar();
};

// ---------------- Cập nhật ----------------
let pendingUpdate = null;
async function checkUpdate(manual) {
  try {
    const u = await T.updater.check();
    if (!u) {
      if (manual) toast("Bạn đang dùng bản mới nhất");
      $("#upd-banner").style.display = "none";
      return null;
    }
    pendingUpdate = u;
    $("#upd-title").textContent = `Có bản mới ${u.version} (đang dùng ${u.currentVersion})`;
    $("#upd-notes").textContent = (u.body || "").split("\n")[0];
    $("#upd-banner").style.display = "";
    if (manual) toast(`Có bản mới ${u.version}`);
    return u;
  } catch (e) {
    if (manual) toast("Không kiểm tra được cập nhật: " + e);
    return null;
  }
}
async function installUpdate() {
  const u = pendingUpdate || (await checkUpdate(true));
  if (!u) return;
  if (!(await modal({ title: `Cập nhật lên ${u.version}?`, text: "App sẽ tải về, cài và tự mở lại (chạy nền sẽ tự chạy lại).", ok: "Cập nhật" }))) return;
  const btn = $("#upd-go");
  btn.disabled = true;
  let total = 0, got = 0;
  try {
    await u.downloadAndInstall((ev) => {
      if (ev.event === "Started") total = ev.data.contentLength || 0;
      if (ev.event === "Progress") { got += ev.data.chunkLength; btn.textContent = total ? `Đang tải ${Math.round((got * 100) / total)}%` : "Đang tải…"; }
      if (ev.event === "Finished") btn.textContent = "Đang cài…";
    });
    await T.process.relaunch();
  } catch (e) {
    btn.disabled = false; btn.textContent = "Cập nhật ngay";
    toast("Cập nhật lỗi: " + e);
  }
}
$("#upd-go").onclick = installUpdate;

// ---------------- Khởi động ----------------
(async function init() {
  const s = await loadSettings();
  CFG = s.config; UI = s.ui || {}; DATA_DIR = s.data_dir;
  await refresh();
  loadRecent();
  if (s.start) go(s.start);
  checkUpdate(false);
  setInterval(() => checkUpdate(false), 6 * 3600 * 1000);
  if (hasFB()) invoke("fb_page_info").then(refresh).catch(() => {});
  setInterval(refresh, 3000);
  setInterval(() => { if ($("#p-log").classList.contains("active") || STATUS.busy) pollLogs(); }, 1500);
  setInterval(() => { if ($("#p-overview").classList.contains("active")) loadRecent(); }, 10000);
})();
