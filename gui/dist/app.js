// saniwalens desktop GUI frontend (Tauri Slice 1) — zero-build ES module.
// Talks to the backend through Tauri v2's global bridge (`withGlobalTauri`),
// renders the same typed payloads the web API serves, and keeps every
// backend-derived string out of innerHTML (textContent only).
// Contract: docs/specs/gui.md "Frontend Contract (gui/dist/)".
//
// Style note: every string in this file is double-quoted. The CP932 gate
// extracts ja copy from this source text (guiSourceEntries in
// e2e/scripts/cp932-check.mjs, the boot.js tiny-fix t1 precedent), and that
// extraction reads double-quoted literals only.

const bridge = window.__TAURI__;
const invoke = bridge && bridge.core ? bridge.core.invoke : undefined;
const listen = bridge && bridge.event ? bridge.event.listen : undefined;

const PROGRESS_EVENT = "saniwalens://progress";
const VIEWS = ["doctor", "waste", "inventory", "usage"];

// --- i18n ----------------------------------------------------------------

// en/ja keep identical key sets; the boot assert below checks that. ja copy
// stays inside CP932 (the horizontal bar is U+2015, never U+2014) and the
// gate walks every ja literal in this file.
const DICTIONARIES = {
  en: {
    "rail.harness": "Harness",
    "rail.window": "Window",
    "window.lastPlaceholder": "e.g. 7d",
    "window.sincePlaceholder": "e.g. 2026-01-01",
    "window.untilPlaceholder": "e.g. 2026-12-31",
    "rail.scope": "Scope",
    "rail.language": "Language",
    "rail.analyze": "Analyze",
    "rail.analyzing": "Analyzing...",
    "rail.store": "Store",
    "rail.reveal": "Reveal",
    "rail.analyzedAt": "Analyzed at",
    "rail.sessions": "Sessions",
    "rail.projects": "Projects",
    "progress.title": "Progress",
    "progress.busy": "Analyze is already running.",
    "progress.summary": "Analyzed {sessions} sessions ({skipped} skipped, {spans} source spans).",
    "progress.done": "Done",
    "progress.failed": "Failed",
    "stage.prepare": "Preparing...",
    "stage.read": "Reading transcripts...",
    "stage.surfaces": "Cataloguing surfaces...",
    "stage.store": "Writing store...",
    "stage.advisor": "Running advisor...",
    "tabs.doctor": "Doctor",
    "tabs.waste": "Waste",
    "tabs.inventory": "Inventory",
    "tabs.usage": "Usage",
    "empty.noStore.title": "No store yet",
    "empty.noStore.hint": "Run Analyze to build the store from this harness's transcripts; the views then read it. Nothing is written until you run it.",
    "empty.noData.title": "Nothing in this window",
    "empty.noData.hint": "No sessions match the current window and scope. Widen the window, clear the scope, or run Analyze again.",
    "error.title": "Something went wrong",
    "error.noBridge": "Tauri bridge not found. Open the window bundled with saniwalens-gui.",
    "section.global": "Global",
    "section.projects": "Projects",
    "section.agents": "By agent",
    "section.friction": "Friction categories",
    "section.surfaces": "Surfaces to look at",
    "section.skills": "By skill",
    "card.mainOut": "Main output",
    "card.subTokens": "Subagent tokens",
    "card.subAgents": "Subagent runs",
    "card.configTokens": "Config tokens",
    "card.floor": "Floor",
    "card.cdPct": "Cd share",
    "card.steerPct": "Steer share",
    "card.correctPct": "Correct share",
    "card.wedges": "Wedges",
    "card.unknownModes": "Unknown load modes",
    "card.unresolvedRules": "Unresolved rules",
    "card.surfaces": "Surfaces",
    "card.staticTotal": "Static tokens (known)",
    "card.startupTotal": "Startup tokens (known)",
    "card.coverage": "Agent split coverage",
    "coverage.line": "Known {knownTokens} / {totalTokens} tokens, {knownRuns} / {totalRuns} runs.",
    "savings.tokens": "Tokens",
    "savings.unknown_schema": "Unknown schema",
    "savings.declutter": "Declutter",
    "findings.unused": "Unused",
    "findings.alwaysOnHeavy": "Always-on heavy",
    "agent.unknown": "(unknown)",
    "note.unknownModes": "Unknown load modes: {labels}",
    "note.unresolvedRules": "Unresolved rules: {labels}",
    "head.agent": "Agent",
    "head.runs": "Runs",
    "head.outTokens": "Output tokens",
    "head.friction": "Friction category",
    "head.count": "Count",
    "head.projects": "Projects",
    "head.thrash": "Thrash files",
    "head.project": "Project",
    "head.root": "Root",
    "head.unused": "Unused",
    "head.alwaysOnHeavy": "Always-on heavy",
    "head.wedge": "Wedge",
    "head.kind": "Kind",
    "head.surface": "Surface",
    "head.finding": "Finding",
    "head.scope": "Scope",
    "head.savings": "Saving",
    "head.savingsTokens": "Startup tokens",
    "head.uses": "Uses",
    "head.suggestion": "Suggestion",
    "head.staticTokens": "Static tokens",
    "head.startupTokens": "Startup tokens",
    "head.onDemandTokens": "On-demand tokens",
    "head.loadMode": "Load mode",
    "head.status": "Status",
    "head.skill": "Skill",
    "head.invocations": "Invocations",
    "head.ctxGrowth": "Ctx growth",
    "head.durationSec": "Duration (s)",
  },
  ja: {
    "rail.harness": "ハーネス",
    "rail.window": "期間",
    "window.lastPlaceholder": "例: 7d",
    "window.sincePlaceholder": "例: 2026-01-01",
    "window.untilPlaceholder": "例: 2026-12-31",
    "rail.scope": "スコープ",
    "rail.language": "言語",
    "rail.analyze": "解析",
    "rail.analyzing": "解析中...",
    "rail.store": "ストア",
    "rail.reveal": "保存場所を表示",
    "rail.analyzedAt": "解析日時",
    "rail.sessions": "セッション",
    "rail.projects": "プロジェクト",
    "progress.title": "進捗",
    "progress.busy": "解析がすでに実行中です。",
    "progress.summary": "セッション {sessions} 件を解析しました（スキップ {skipped} 件、入力スパン {spans} 件）。",
    "progress.done": "完了",
    "progress.failed": "失敗",
    "stage.prepare": "準備中...",
    "stage.read": "読み込み中...",
    "stage.surfaces": "設定を目録化中...",
    "stage.store": "ストアに書き込み中...",
    "stage.advisor": "アドバイザー実行中...",
    "tabs.doctor": "診断",
    "tabs.waste": "ムダ",
    "tabs.inventory": "目録",
    "tabs.usage": "利用実績",
    "empty.noStore.title": "ストアがまだありません",
    "empty.noStore.hint": "「解析」を実行すると、このハーネスのトランスクリプトからストアが作られ、各ビューはその結果を読みます。実行するまで書き込みは行われません。",
    "empty.noData.title": "この期間のデータはありません",
    "empty.noData.hint": "現在の期間とスコープに一致するセッションがありません。期間を広げる、スコープを空にする、解析をやり直す、のいずれかを試してください。",
    "error.title": "問題が発生しました",
    "error.noBridge": "Tauri ブリッジが見つかりません。saniwalens-gui 同梱のウィンドウから開いてください。",
    "section.global": "全体",
    "section.projects": "プロジェクト",
    "section.agents": "エージェント別",
    "section.friction": "摩擦カテゴリ",
    "section.surfaces": "着目すべき設定面",
    "section.skills": "スキル別",
    "card.mainOut": "メイン出力",
    "card.subTokens": "サブエージェント トークン",
    "card.subAgents": "サブエージェント実行",
    "card.configTokens": "設定トークン",
    "card.floor": "フロア",
    "card.cdPct": "cd 比率",
    "card.steerPct": "ステア比率",
    "card.correctPct": "訂正比率",
    "card.wedges": "ウェッジ",
    "card.unknownModes": "不明なロードモード",
    "card.unresolvedRules": "未解決ルール",
    "card.surfaces": "設定面",
    "card.staticTotal": "静的トークン（既知）",
    "card.startupTotal": "起動トークン（既知）",
    "card.coverage": "エージェント分割カバー率",
    "coverage.line": "既知 {knownTokens} / {totalTokens} トークン、{knownRuns} / {totalRuns} 実行。",
    "savings.tokens": "トークン",
    "savings.unknown_schema": "未解決スキーマ",
    "savings.declutter": "整理",
    "findings.unused": "未使用",
    "findings.alwaysOnHeavy": "常時ロード肥大",
    "agent.unknown": "（不明）",
    "note.unknownModes": "不明なロードモード: {labels}",
    "note.unresolvedRules": "未解決ルール: {labels}",
    "head.agent": "エージェント",
    "head.runs": "実行",
    "head.outTokens": "出力トークン",
    "head.friction": "摩擦カテゴリ",
    "head.count": "件数",
    "head.projects": "プロジェクト数",
    "head.thrash": "連続リトライ編集",
    "head.project": "プロジェクト",
    "head.root": "ルート",
    "head.unused": "未使用",
    "head.alwaysOnHeavy": "常時ロード肥大",
    "head.wedge": "ウェッジ",
    "head.kind": "種別",
    "head.surface": "対象",
    "head.finding": "指摘",
    "head.scope": "スコープ",
    "head.savings": "削減",
    "head.savingsTokens": "起動トークン",
    "head.uses": "使用",
    "head.suggestion": "提案",
    "head.staticTokens": "静的トークン",
    "head.startupTokens": "起動トークン",
    "head.onDemandTokens": "必要時トークン",
    "head.loadMode": "ロードモード",
    "head.status": "状態",
    "head.skill": "スキル",
    "head.invocations": "呼び出し",
    "head.ctxGrowth": "文脈増加",
    "head.durationSec": "所要時間 (秒)",
  },
};

let lang = "en";

function t(key, params) {
  const dict = DICTIONARIES[lang] || DICTIONARIES.en;
  let template = dict[key] !== undefined ? dict[key] : DICTIONARIES.en[key];
  if (template === undefined) {
    // A typo'd key must never paint the raw key into the page: warn loudly
    // and render the key, the same policy the web i18n module applies.
    console.warn("saniwalens gui i18n: missing copy for key \"" + key + "\"");
    return key;
  }
  if (params) {
    for (const name of Object.keys(params)) {
      template = template.split("{" + name + "}").join(String(params[name]));
    }
  }
  return template;
}

// en/ja key symmetry, self-inspected at boot (the CP932 gate walks the ja
// literals; this assert is the en-side counterpart the web parity test
// provides for the web assets, which this window-bound module cannot offer
// to Node).
function assertDictionaryParity() {
  const en = Object.keys(DICTIONARIES.en).sort();
  const ja = Object.keys(DICTIONARIES.ja).sort();
  const enOnly = en.filter((key) => !ja.includes(key));
  const jaOnly = ja.filter((key) => !en.includes(key));
  if (enOnly.length > 0 || jaOnly.length > 0) {
    console.error("saniwalens gui i18n: en/ja key sets differ", { enOnly, jaOnly });
  }
}

// --- DOM helpers ----------------------------------------------------------

function byId(id) {
  const node = document.getElementById(id);
  if (!node) throw new Error("missing element: #" + id);
  return node;
}

function el(tag, className, text) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text !== undefined && text !== null) node.textContent = text;
  return node;
}

function errorText(err) {
  if (typeof err === "string") return err;
  if (err instanceof Error) return err.message;
  try {
    return JSON.stringify(err);
  } catch {
    return String(err);
  }
}

function fmtInt(value) {
  if (value === null || value === undefined) return "-";
  return Number(value).toLocaleString(lang === "ja" ? "ja-JP" : "en-US");
}

// One view section: a heading plus any number of pre-built children.
function section(titleKey, children) {
  const box = el("section", "view-section");
  box.appendChild(el("h2", "section-heading", t(titleKey)));
  for (const child of children) box.appendChild(child);
  return box;
}

function cardRow(cards) {
  const row = el("div", "card-row");
  for (const [label, value] of cards) {
    const card = el("div", "card");
    card.appendChild(el("span", "card-label", label));
    card.appendChild(el("span", "card-value", typeof value === "number" ? fmtInt(value) : String(value)));
    row.appendChild(card);
  }
  return row;
}

// Build a table from column specs and rows. Columns carry `numeric` (right
// aligned tabular numerals) and `wrap` (break long backend strings). Every
// cell reaches the DOM through textContent.
function dataTable(columns, rows) {
  const wrap = el("div", "table-wrap");
  const table = el("table");
  const head = el("thead");
  const headRow = el("tr");
  for (const column of columns) {
    const th = el("th", column.numeric ? "num" : undefined, column.label);
    headRow.appendChild(th);
  }
  head.appendChild(headRow);
  table.appendChild(head);
  const body = el("tbody");
  for (const row of rows) {
    const tr = el("tr");
    row.forEach((value, index) => {
      const column = columns[index];
      const td = el("td", (column.numeric ? "num " : "") + (column.wrap ? "wrap" : ""));
      if (value === null || value === undefined || value === "") {
        td.textContent = "-";
      } else if (column.numeric && typeof value === "number") {
        td.textContent = fmtInt(value);
      } else {
        td.textContent = String(value);
      }
      tr.appendChild(td);
    });
    body.appendChild(tr);
  }
  table.appendChild(body);
  wrap.appendChild(table);
  return wrap;
}

function tableNote(text) {
  return el("p", "table-note", text);
}

function tokenSum(rows, field) {
  let total = 0;
  for (const row of rows) {
    if (typeof row[field] === "number") total += row[field];
  }
  return total;
}

// --- state ----------------------------------------------------------------

const dom = {};
let lastMeta = null;
let activeView = "doctor";
let viewSeq = 0;
let analyzeRunning = false;

// --- panels ----------------------------------------------------------------

function showErrorPanel(message) {
  dom.errorMessage.textContent = message;
  dom.errorPanel.hidden = false;
  dom.emptyPanel.hidden = true;
  dom.viewStage.replaceChildren();
}

function hideErrorPanel() {
  dom.errorPanel.hidden = true;
  dom.errorMessage.textContent = "";
}

function showEmptyPanel(title, hint) {
  dom.emptyTitle.textContent = title;
  dom.emptyHint.textContent = hint;
  dom.emptyPanel.hidden = false;
  dom.viewStage.replaceChildren();
}

// --- rail ------------------------------------------------------------------

function applyStaticI18n() {
  document.documentElement.lang = lang;
  for (const node of document.querySelectorAll("[data-i18n]")) {
    node.textContent = t(node.dataset.i18n);
  }
  for (const node of document.querySelectorAll("[data-i18n-placeholder]")) {
    node.placeholder = t(node.dataset.i18nPlaceholder);
  }
  for (const button of dom.langButtons) {
    button.classList.toggle("is-active", button.dataset.lang === lang);
  }
}

function setLang(next) {
  lang = DICTIONARIES[next] ? next : "en";
  applyStaticI18n();
  renderStoreStatus();
}

function initHarnessSelect(meta) {
  dom.harnessSelect.replaceChildren();
  for (const option of meta.availableHarnesses) {
    const optionNode = document.createElement("option");
    optionNode.value = option.id;
    optionNode.textContent = option.displayName;
    dom.harnessSelect.appendChild(optionNode);
  }
  dom.harnessSelect.value = meta.harness;
}

// Store identity comes from get_meta; the view responses contribute the
// window-filtered counts (setCounts).
function renderStoreStatus() {
  if (!lastMeta) return;
  dom.storePath.textContent = lastMeta.storePath;
  dom.revealButton.hidden = !lastMeta.storeExists;
  dom.storeAnalyzedAt.textContent = lastMeta.analyzedAt || "-";
  if (!lastMeta.storeExists) {
    dom.storeSessions.textContent = "-";
    dom.storeProjects.textContent = "-";
  }
}

function setCounts(storeExists, sessions, projects) {
  dom.storeSessions.textContent = storeExists ? fmtInt(sessions) : "-";
  dom.storeProjects.textContent = storeExists ? fmtInt(projects) : "-";
}

// --- view loading (race-guarded) --------------------------------------------

async function loadCurrentView() {
  const reqId = ++viewSeq;
  hideErrorPanel();
  const params = { view: activeView };
  const harness = dom.harnessSelect.value;
  if (harness) params.harness = harness;
  const scope = dom.scopeInput.value.trim();
  if (scope) params.scope = scope;
  const last = dom.windowLast.value.trim();
  if (last) params.last = last;
  const since = dom.windowSince.value.trim();
  if (since) params.since = since;
  const until = dom.windowUntil.value.trim();
  if (until) params.until = until;
  try {
    const response = await invoke("get_view", params);
    if (reqId !== viewSeq) return; // a newer request superseded this one
    renderViewResponse(response);
  } catch (err) {
    if (reqId !== viewSeq) return;
    showErrorPanel(errorText(err));
  }
}

function renderViewResponse(response) {
  setCounts(response.storeExists, response.sessionCount, response.projectCount);
  if (!response.storeExists) {
    // A missing store is the clean empty state guiding to Analyze — the
    // backend answers with the web's store_exists/empty contract, never an
    // error, so the window never turns it into one.
    showEmptyPanel(t("empty.noStore.title"), t("empty.noStore.hint"));
    return;
  }
  if (response.empty) {
    showEmptyPanel(t("empty.noData.title"), t("empty.noData.hint"));
    return;
  }
  hideErrorPanel();
  dom.emptyPanel.hidden = true;
  const render = VIEW_RENDERERS[response.view];
  if (!render) {
    showErrorPanel("unknown view: " + String(response.view));
    return;
  }
  dom.viewStage.replaceChildren(render(response.payload));
}

// --- view renderers ---------------------------------------------------------

function surfaceRow(categoryKey, surface) {
  return [
    t(categoryKey),
    surface.kind,
    surface.id,
    surface.startup_tokens,
    surface.on_demand_tokens,
  ];
}

function renderDoctor(payload) {
  const frag = document.createDocumentFragment();
  const global = payload.global;
  if (global) {
    const cards = [
      [t("card.mainOut"), global.main_out],
      [t("card.subTokens"), global.sub_tokens],
      [t("card.subAgents"), global.sub_agents],
      [t("card.configTokens"), global.config_tokens],
      [t("card.floor"), global.floor],
    ];
    if (global.cd_pct !== null && global.cd_pct !== undefined) {
      cards.push([t("card.cdPct"), global.cd_pct + "%"]);
    }
    if (global.steer_pct !== null && global.steer_pct !== undefined) {
      cards.push([t("card.steerPct"), global.steer_pct + "%"]);
    }
    if (global.correct_pct !== null && global.correct_pct !== undefined) {
      cards.push([t("card.correctPct"), global.correct_pct + "%"]);
    }
    const surfaces = [
      ...global.unused.map((surface) => surfaceRow("findings.unused", surface)),
      ...global.always_on_heavy.map((surface) => surfaceRow("findings.alwaysOnHeavy", surface)),
    ];
    frag.appendChild(section("section.global", [
      cardRow(cards),
      dataTable(
        [
          { label: t("head.agent") },
          { label: t("head.runs"), numeric: true },
          { label: t("head.outTokens"), numeric: true },
        ],
        global.agents.map((agent) => [
          agent.agent || t("agent.unknown"),
          agent.runs,
          agent.out_tokens,
        ]),
      ),
      dataTable(
        [
          { label: t("head.friction"), wrap: true },
          { label: t("head.count"), numeric: true },
          { label: t("head.projects"), numeric: true },
        ],
        global.friction_global.map((category) => [
          category.label,
          category.count,
          category.projects,
        ]),
      ),
      dataTable(
        [
          { label: t("head.finding") },
          { label: t("head.kind") },
          { label: t("head.surface"), wrap: true },
          { label: t("head.startupTokens"), numeric: true },
          { label: t("head.onDemandTokens"), numeric: true },
        ],
        surfaces,
      ),
    ]));
  }
  frag.appendChild(section("section.projects", [
    dataTable(
      [
        { label: t("head.project"), wrap: true },
        { label: t("head.root"), wrap: true },
        { label: t("head.friction"), numeric: true },
        { label: t("head.count"), numeric: true },
        { label: t("head.thrash"), numeric: true },
        { label: t("head.unused"), numeric: true },
        { label: t("head.alwaysOnHeavy"), numeric: true },
      ],
      payload.projects.map((project) => [
        project.project,
        project.root,
        project.friction.length,
        project.friction.reduce((sum, category) => sum + category.count, 0),
        project.thrash.length,
        project.unused.length,
        project.always_on_heavy.length,
      ]),
    ),
  ]));
  return frag;
}

function savingsLabel(kind) {
  const key = "savings." + kind;
  const label = t(key);
  return label === key ? String(kind) : label;
}

function renderWaste(payload) {
  const frag = document.createDocumentFragment();
  frag.appendChild(cardRow([
    [t("card.wedges"), payload.wedges.length],
    [t("card.unknownModes"), payload.unknown_load_modes.count],
    [t("card.unresolvedRules"), payload.unresolved_rules.length],
  ]));
  frag.appendChild(dataTable(
    [
      { label: t("head.wedge"), wrap: true },
      { label: t("head.kind"), wrap: true },
      { label: t("head.surface"), wrap: true },
      { label: t("head.scope"), wrap: true },
      { label: t("head.project"), wrap: true },
      { label: t("head.savings") },
      { label: t("head.savingsTokens"), numeric: true },
      { label: t("head.uses"), numeric: true },
      { label: t("head.suggestion"), wrap: true },
    ],
    payload.wedges.map((wedge) => [
      wedge.wedge,
      wedge.kind,
      wedge.id,
      wedge.scope,
      wedge.project,
      savingsLabel(wedge.savings),
      wedge.savings_tokens,
      wedge.uses,
      wedge.suggestion,
    ]),
  ));
  if (payload.unknown_load_modes.labels.length > 0) {
    frag.appendChild(tableNote(t("note.unknownModes", {
      labels: payload.unknown_load_modes.labels.join(", "),
    })));
  }
  if (payload.unresolved_rules.length > 0) {
    frag.appendChild(tableNote(t("note.unresolvedRules", {
      labels: payload.unresolved_rules.join(", "),
    })));
  }
  return frag;
}

function renderInventory(payload) {
  const frag = document.createDocumentFragment();
  frag.appendChild(cardRow([
    [t("card.surfaces"), payload.surfaces.length],
    [t("card.staticTotal"), tokenSum(payload.surfaces, "static_tokens")],
    [t("card.startupTotal"), tokenSum(payload.surfaces, "startup_tokens")],
  ]));
  frag.appendChild(dataTable(
    [
      { label: t("head.kind") },
      { label: t("head.surface"), wrap: true },
      { label: t("head.scope"), wrap: true },
      { label: t("head.project"), wrap: true },
      { label: t("head.staticTokens"), numeric: true },
      { label: t("head.startupTokens"), numeric: true },
      { label: t("head.uses"), numeric: true },
      { label: t("head.loadMode") },
      { label: t("head.status") },
    ],
    payload.surfaces.map((surface) => [
      surface.kind,
      surface.id,
      surface.scope,
      surface.project,
      surface.static_tokens,
      surface.startup_tokens,
      surface.uses,
      surface.load_mode,
      surface.status,
    ]),
  ));
  return frag;
}

function renderUsage(payload) {
  const frag = document.createDocumentFragment();
  frag.appendChild(cardRow([
    [t("card.mainOut"), payload.tokens.main_out],
    [t("card.subTokens"), payload.tokens.sub_tokens],
    [t("card.subAgents"), payload.tokens.sub_agents],
  ]));
  const split = payload.agent_split;
  frag.appendChild(tableNote(t("coverage.line", {
    knownTokens: fmtInt(split.known_tokens),
    totalTokens: fmtInt(split.total_tokens),
    knownRuns: fmtInt(split.known_runs),
    totalRuns: fmtInt(split.total_runs),
  })));
  frag.appendChild(section("section.agents", [
    dataTable(
      [
        { label: t("head.agent") },
        { label: t("head.runs"), numeric: true },
        { label: t("head.outTokens"), numeric: true },
      ],
      payload.agents.map((agent) => [
        agent.agent || t("agent.unknown"),
        agent.runs,
        agent.out_tokens,
      ]),
    ),
  ]));
  frag.appendChild(section("section.skills", [
    dataTable(
      [
        { label: t("head.skill"), wrap: true },
        { label: t("head.invocations"), numeric: true },
        { label: t("head.outTokens"), numeric: true },
        { label: t("head.ctxGrowth"), numeric: true },
        { label: t("head.durationSec"), numeric: true },
      ],
      payload.skills.map((skill) => [
        skill.skill,
        skill.invocations,
        skill.out_tokens,
        skill.ctx_growth,
        Math.round(skill.duration_sec),
      ]),
    ),
  ]));
  return frag;
}

const VIEW_RENDERERS = {
  doctor: renderDoctor,
  waste: renderWaste,
  inventory: renderInventory,
  usage: renderUsage,
};

// --- progress ----------------------------------------------------------------

function stageLabel(stage) {
  if (stage === "done") return t("progress.done");
  if (stage === "failed") return t("progress.failed");
  const key = "stage." + stage;
  const label = t(key);
  // An unknown future stage name shows raw instead of the missing-key
  // placeholder: the wire vocabulary belongs to the backend.
  return label === key ? String(stage) : label;
}

function onProgressFrame(frame) {
  const item = el("li");
  if (frame.stage === "done" || frame.stage === "failed") {
    item.classList.add("is-terminal-" + frame.stage);
  }
  item.appendChild(el("span", "stage-name", stageLabel(frame.stage)));
  if (typeof frame.done === "number" && typeof frame.total === "number") {
    item.appendChild(document.createTextNode(" " + fmtInt(frame.done) + " / " + fmtInt(frame.total)));
  }
  if (frame.message) {
    // Backend detail text: textContent, never markup.
    item.appendChild(document.createTextNode(" " + frame.message));
  }
  dom.progressLog.appendChild(item);
  dom.progressLog.scrollTop = dom.progressLog.scrollHeight;
}

function appendProgressSummary(stats) {
  onProgressFrame({
    stage: "done",
    message: t("progress.summary", {
      sessions: stats.sessions,
      skipped: stats.skipped,
      spans: stats.spans_total,
    }),
  });
}

// --- actions ------------------------------------------------------------------

async function onAnalyzeClick() {
  if (analyzeRunning) return;
  analyzeRunning = true;
  dom.analyzeButton.disabled = true;
  dom.analyzeButton.textContent = t("rail.analyzing");
  dom.progressPanel.hidden = false;
  dom.progressLog.replaceChildren();
  // Subscribe before invoking so the earliest frames cannot be missed; the
  // backend emits stage frames plus one terminal done/failed frame.
  let unlisten = () => {};
  try {
  // Tauri delivers an Event envelope ({event, id, payload}); the frame the
  // backend emits is the payload. Passing the envelope straight through
  // rendered every stage as "undefined".
  unlisten = await listen(PROGRESS_EVENT, (event) => onProgressFrame(event.payload));
  } catch {
    // Progress is best-effort; the returned outcome is authoritative.
  }
  try {
    const harness = dom.harnessSelect.value;
    const outcome = await invoke("run_analyze", { harness: harness || undefined });
    if (outcome.ok) {
      if (outcome.stats) appendProgressSummary(outcome.stats);
      await refreshMeta();
      await loadCurrentView();
    } else if (outcome.alreadyRunning) {
      onProgressFrame({ stage: "failed", message: t("progress.busy") });
    } else {
      onProgressFrame({ stage: "failed", message: outcome.error || "" });
      showErrorPanel(outcome.error || "");
    }
  } catch (err) {
    showErrorPanel(errorText(err));
  } finally {
    unlisten();
    analyzeRunning = false;
    dom.analyzeButton.disabled = false;
    dom.analyzeButton.textContent = t("rail.analyze");
  }
}

async function refreshMeta() {
  try {
    lastMeta = await invoke("get_meta");
    renderStoreStatus();
  } catch {
    // The view already refreshed its own counts; meta is supplementary here.
  }
}

async function onRevealClick() {
  if (!lastMeta) return;
  try {
    await invoke("reveal_store", { path: lastMeta.storePath });
  } catch (err) {
    showErrorPanel(errorText(err));
  }
}

// --- boot ------------------------------------------------------------------

function bindEvents() {
  dom.tabs.addEventListener("click", (event) => {
    const button = event.target.closest("[data-view]");
    if (!button) return;
    const view = button.dataset.view;
    if (!VIEWS.includes(view) || view === activeView) return;
    activeView = view;
    for (const tab of dom.tabs.querySelectorAll("[data-view]")) {
      const selected = tab.dataset.view === activeView;
      tab.classList.toggle("is-active", selected);
      tab.setAttribute("aria-selected", selected ? "true" : "false");
    }
    loadCurrentView();
  });
  for (const button of dom.langButtons) {
    button.addEventListener("click", () => {
      if (button.dataset.lang === lang) return;
      setLang(button.dataset.lang);
      loadCurrentView();
    });
  }
  dom.analyzeButton.addEventListener("click", onAnalyzeClick);
  dom.revealButton.addEventListener("click", onRevealClick);
  dom.harnessSelect.addEventListener("change", loadCurrentView);
  for (const input of [dom.scopeInput, dom.windowLast, dom.windowSince, dom.windowUntil]) {
    input.addEventListener("change", loadCurrentView);
    input.addEventListener("keydown", (event) => {
      if (event.key === "Enter") loadCurrentView();
    });
  }
}

async function boot() {
  dom.versionBadge = byId("version-badge");
  dom.harnessSelect = byId("harness-select");
  dom.windowLast = byId("window-last");
  dom.windowSince = byId("window-since");
  dom.windowUntil = byId("window-until");
  dom.scopeInput = byId("scope-input");
  dom.langButtons = Array.from(document.querySelectorAll(".lang-button"));
  dom.analyzeButton = byId("analyze-button");
  dom.progressPanel = byId("progress-panel");
  dom.progressLog = byId("progress-log");
  dom.storePath = byId("store-path");
  dom.revealButton = byId("reveal-button");
  dom.storeAnalyzedAt = byId("store-analyzed-at");
  dom.storeSessions = byId("store-sessions");
  dom.storeProjects = byId("store-projects");
  dom.tabs = byId("tabs");
  dom.errorPanel = byId("error-panel");
  dom.errorMessage = byId("error-message");
  dom.emptyPanel = byId("empty-panel");
  dom.emptyTitle = byId("empty-title");
  dom.emptyHint = byId("empty-hint");
  dom.viewStage = byId("view-stage");

  if (!invoke || !listen) {
    applyStaticI18n();
    showErrorPanel(t("error.noBridge"));
    return;
  }
  assertDictionaryParity();
  bindEvents();
  try {
    lastMeta = await invoke("get_meta");
    initHarnessSelect(lastMeta);
    setLang(lastMeta.language === "ja" ? "ja" : "en");
  } catch (err) {
    applyStaticI18n();
    showErrorPanel(errorText(err));
  }
  // Non-fatal: the badge stays hidden when the stamp is unreadable.
  try {
    const version = await invoke("get_app_version");
    if (version) {
      dom.versionBadge.textContent = version;
      dom.versionBadge.hidden = false;
    }
  } catch {
    // leave the badge hidden
  }
  loadCurrentView();
}

boot();
