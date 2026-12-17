// Static wiring smoke for the Tauri GUI frontend (Slice 2, Task D;
// extended for Slice 3a: the transcript-root picker, and for PBI 15: the
// config editor tab).
//
// What this is: a stand-in for opening the real window. It cross-checks
// gui/dist/index.html against gui/dist/app.js with node stdlib only:
// every one of the 12 views must have a tab button, a VIEWS entry, a
// VIEW_RENDERERS entry pointing at a defined render function, and an
// en/ja tabs.* label; and the trend view must keep its inline-SVG chart
// path (renderTrend -> renderTrendChart -> .chart-svg via
// createElementNS, no libraries, no CDN, no build step). The Slice 3a
// extension pins the root picker the same way: the rail elements exist in
// the HTML, the drop path arrives only through the Tauri window event
// (never competing DOM drop handlers), the dialog opens a single folder,
// the override rides run_analyze as projectsRoot, and the two pure helpers
// (coerceDialogSelection, mapRootError) are extracted from the source and
// executed — including a pseudo drop payload flowing through the same
// setProjectsRoot path the dialog picker uses.
//
// Why static instead of a browser: this environment has no Playwright
// browsers and no system chromium, and the zero-build / zero-npm-install
// contract forbids adding them. So runtime rendering cannot be driven
// here; actual on-window eyeballing is left to user confirmation.
// A GREEN run below means the wiring is complete, not that pixels were
// seen.
//
// Usage: node scripts/smoke-gui-wiring.mjs (exit 0 = wired, 1 = broken).

import { readFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import path from "node:path";

const root = path.dirname(path.dirname(fileURLToPath(import.meta.url)));
const htmlPath = path.join(root, "gui", "dist", "index.html");
const appPath = path.join(root, "gui", "dist", "app.js");

const EXPECTED_VIEWS = [
  "doctor",
  "waste",
  "inventory",
  "usage",
  "failures",
  "stuck",
  "trend",
  "models",
  "sessions",
  "prompts",
  "sql",
  "config",
];

const failures = [];
const passes = [];

function check(name, ok, detail) {
  if (ok) {
    passes.push("ok: " + name);
  } else {
    failures.push("FAIL: " + name + (detail ? " -- " + detail : ""));
  }
}

const html = await readFile(htmlPath, "utf8");
const js = await readFile(appPath, "utf8");

// (1) Tab buttons in index.html: all 12 present exactly once, no extras.
const tabViews = [...html.matchAll(/data-view="([a-z]+)"/g)].map((m) => m[1]);
check(
  "index.html has all 12 data-view tabs",
  JSON.stringify(tabViews) === JSON.stringify(EXPECTED_VIEWS),
  "found [" + tabViews.join(", ") + "]",
);

// (2) VIEWS array in app.js matches the same 11.
const viewsMatch = js.match(/const VIEWS = \[([^\]]*)\]/);
const viewsList = viewsMatch
  ? [...viewsMatch[1].matchAll(/"([a-z]+)"/g)].map((m) => m[1])
  : [];
check(
  "app.js VIEWS lists all 12 views",
  JSON.stringify(viewsList) === JSON.stringify(EXPECTED_VIEWS),
  "found [" + viewsList.join(", ") + "]",
);

// (3) VIEW_RENDERERS: one entry per view, each naming a defined function.
const renderersBlock = js.match(/const VIEW_RENDERERS = \{([\s\S]*?)\};/);
const rendererEntries = renderersBlock
  ? [...renderersBlock[1].matchAll(/(\w+):\s*(render\w+)/g)]
  : [];
const definedRenders = new Set(
  [...js.matchAll(/function (render\w+)\(/g)].map((m) => m[1]),
);
for (const view of EXPECTED_VIEWS) {
  const entry = rendererEntries.find(([, name]) => name === view);
  check(
    "VIEW_RENDERERS maps " + view + " to a defined renderer",
    Boolean(entry) && definedRenders.has(entry[2]),
    entry
      ? "maps to " + entry[2] + " (defined: " + definedRenders.has(entry[2]) + ")"
      : "no entry for " + view,
  );
}

// (4) en/ja dictionary key symmetry, with tabs.* labels for all 12.
function dictKeys(block) {
  return [...block.matchAll(/"([A-Za-z0-9_.]+)":/g)].map((m) => m[1]);
}
const enStart = js.indexOf("en: {");
const jaStart = js.indexOf("ja: {");
const jaEnd = js.indexOf("\n};", jaStart);
const enKeys = dictKeys(js.slice(enStart, jaStart));
const jaKeys = dictKeys(js.slice(jaStart, jaEnd));
for (const view of EXPECTED_VIEWS) {
  const key = "tabs." + view;
  check(
    "dictionaries carry " + key + " in en and ja",
    enKeys.includes(key) && jaKeys.includes(key),
    "en: " + enKeys.includes(key) + ", ja: " + jaKeys.includes(key),
  );
}
check(
  "en/ja dictionary key sets are symmetric",
  JSON.stringify(enKeys) === JSON.stringify(jaKeys),
  "en-only: [" + enKeys.filter((k) => !jaKeys.includes(k)).join(", ") +
    "], ja-only: [" + jaKeys.filter((k) => !enKeys.includes(k)).join(", ") + "]",
);
for (const key of [
  "progress.elapsed",
  "optimize.notice.noAdvisor",
  "optimize.notice.emptyPlan",
  "optimize.timeout",
  "optimize.timeoutPlaceholder",
  "optimize.previewHow",
  "optimize.previewApplicableNote",
  "optimize.previewProposalNote",
  "optimize.noChanges",
  "optimize.diffShow",
  "optimize.diffSummary",
  "optimize.diffTruncated",
  "inventory.clear",
  "inventory.shown",
  "inventory.noMatch",
  "inventory.filterLabel",
  "inventory.filterTextPlaceholder",
  "inventory.filterNumberPlaceholder",
  "inventory.sortHint",
]) {
  check(
    "dictionaries carry " + key + " in en and ja",
    enKeys.includes(key) && jaKeys.includes(key),
    "en: " + enKeys.includes(key) + ", ja: " + jaKeys.includes(key),
  );
}

// (4b) Live run indicator: the spinner + elapsed ids in index.html, driven
// from the app.js busy counter on every long flow.
check(
  "progress panel carries the spinner and elapsed ids",
  html.includes('id="progress-spinner"') && html.includes('id="progress-elapsed"'),
  "the live indicator needs both ids in index.html",
);
check(
  "optimize panel carries the timeout field",
  html.includes('id="optimize-timeout"'),
  "the optimize panel needs the timeout input in index.html",
);
check(
  "optimize panel carries the inline progress feed",
  html.includes('id="optimize-progress"') &&
    html.includes('id="optimize-progress-log"') &&
    html.includes('id="optimize-spinner"') &&
    html.includes('id="optimize-elapsed"'),
  "the optimize panel needs the inline progress ids in index.html",
);
check(
  "busy counter brackets the long flows",
  (js.match(/setBusy\(true\)/g) || []).length >= 5 &&
    (js.match(/setBusy\(false\)/g) || []).length >= 5,
  "analyze, plan, apply, sweep, and rollback must all bracket setBusy",
);

// (5) Trend chart path: renderTrend calls renderTrendChart, which builds
// an inline SVG (.chart-svg) with createElementNS.
check(
  "renderTrendChart is defined",
  definedRenders.has("renderTrendChart"),
  "no function renderTrendChart(",
);
const trendStart = js.indexOf("function renderTrend(");
check(
  "renderTrend routes through renderTrendChart",
  trendStart !== -1 && js.slice(trendStart).includes("renderTrendChart(payload)"),
  "renderTrend body has no renderTrendChart(payload) call",
);
check(
  "chart carries the .chart-svg class",
  js.includes('"chart-svg"'),
  'no "chart-svg" literal',
);
check(
  "chart is built with createElementNS (inline SVG, no library)",
  js.includes("createElementNS"),
  "no createElementNS call",
);

// (6) Slice 3a root picker elements in index.html.
const ROOT_IDS = [
  "root-pick-button",
  "root-reset-button",
  "root-dropzone",
  "root-path",
  "root-rerun-hint",
];
for (const id of ROOT_IDS) {
  check(
    "index.html carries #" + id,
    html.includes('id="' + id + '"'),
    "no id=\"" + id + "\" in index.html",
  );
}

// (7) Slice 3a wiring in app.js: one drop path, one dialog path, one IPC arg.
const ROOT_DICT_KEYS = [
  "rail.root",
  "root.choose",
  "root.reset",
  "root.dropHint",
  "root.default",
  "root.rerun",
  "root.error.empty",
  "root.error.missing",
  "root.error.notDir",
];
for (const key of ROOT_DICT_KEYS) {
  check(
    "dictionaries carry " + key + " in en and ja",
    enKeys.includes(key) && jaKeys.includes(key),
    "en: " + enKeys.includes(key) + ", ja: " + jaKeys.includes(key),
  );
}
check(
  "drop arrives via the Tauri window event",
  js.includes('"tauri://drag-drop"'),
  'no "tauri://drag-drop" listener',
);
check(
  "drop highlight tracks drag-over/leave window events",
  js.includes('"tauri://drag-over"') && js.includes('"tauri://drag-leave"'),
  "missing drag-over/drag-leave highlight",
);
check(
  "no competing DOM drop handlers (Tauri owns the gesture)",
  !js.includes('addEventListener("drop"') &&
    !js.includes("addEventListener('drop'") &&
    !html.includes("ondrop"),
  "a DOM drop handler would compete with dragDropEnabled",
);
check(
  "picker opens a single folder dialog",
  js.includes("directory: true") && js.includes("multiple: false"),
  "no { directory: true, multiple: false } open call",
);
check(
  "picker reaches the dialog plugin",
  js.includes("plugin:dialog|open") && js.includes("dialog.open"),
  "neither the bridge dialog.open nor the plugin:dialog|open fallback",
);
check(
  "analyze carries the override as projectsRoot",
  js.includes("projectsRoot"),
  "no projectsRoot in the run_analyze invoke",
);
check(
  "dialog cancel leaves root state untouched",
  js.includes("if (picked === null) return"),
  "no cancel guard after coerceDialogSelection",
);

// (9) Slice 3b Task B plan side: the rail導線 into the plan → review flow.
// Harness and scope ride the existing rail controls; only the directives
// textarea lives in the optimize panel.
const OPTIMIZE_IDS = [
  "optimize-open-button",
  "optimize-panel",
  "optimize-directives",
  "optimize-plan-button",
  "optimize-back-button",
  "optimize-notice",
  "optimize-briefing",
  "optimize-preview",
];
for (const id of OPTIMIZE_IDS) {
  check(
    "index.html carries #" + id,
    html.includes('id="' + id + '"'),
    "no id=\"" + id + "\" in index.html",
  );
}
check(
  "optimize panel starts hidden ([hidden] contract)",
  /id="optimize-panel"[^>]*hidden/.test(html),
  "the optimize panel must hide until the rail導線 opens it",
);
const OPTIMIZE_DICT_KEYS = [
  "optimize.open",
  "optimize.title",
  "optimize.directives",
  "optimize.directivesPlaceholder",
  "optimize.plan",
  "optimize.planning",
  "optimize.back",
  "optimize.briefing",
  "optimize.previewApplicable",
  "optimize.previewProposal",
  "optimize.emptyPlan",
  "optimize.planPath",
  "optimize.none",
  "optimize.notice.busy",
  "optimize.notice.headless",
  "optimize.stagePlan",
  "optimize.stageApply",
];
for (const key of OPTIMIZE_DICT_KEYS) {
  check(
    "dictionaries carry " + key + " in en and ja",
    enKeys.includes(key) && jaKeys.includes(key),
    "en: " + enKeys.includes(key) + ", ja: " + jaKeys.includes(key),
  );
}
check(
  "plan runs through run_optimize_plan",
  js.includes('"run_optimize_plan"'),
  "no run_optimize_plan invoke",
);
check(
  "plan reads the rail harness and scope (no second copy)",
  js.includes("dom.harnessSelect.value") && js.includes("dom.scopeInput.value"),
  "the plan invoke must read the shared rail controls",
);
check(
  "plan carries the panel directives",
  js.includes("dom.optimizeDirectives.value") && js.includes("parseDirectives("),
  "no directives textarea read through parseDirectives",
);
check(
  "optimize stages are told apart by stage string",
  js.includes('stage === "optimize-plan"') && js.includes('stage === "optimize-apply"'),
  "stageLabel must match the optimize-plan / optimize-apply strings",
);
check(
  "optimize panel toggles through [hidden]",
  js.includes("dom.optimizePanel.hidden = false") && js.includes("dom.optimizePanel.hidden = true"),
  "the rail導線 must show/hide #optimize-panel, never remove it",
);
check(
  "leaving the panel through a tab returns to the live view",
  js.includes("showingOptimize"),
  "no showingOptimize guard on the tab path",
);
check(
  "preview distinguishes applicable checkboxes from proposal-only rows",
  js.includes('box.type = "checkbox"') && js.includes("proposalOnly.map("),
  "applicable must offer checkboxes while proposal-only never does",
);
check(
  "plan payload fields are read in the backend's camelCase shape",
  js.includes("plan.planPath") &&
    js.includes("plan.proposalOnly") &&
    js.includes("change.expectedSha256") &&
    js.includes("change.afterText"),
  "the frontend must read the camelCase OptimizePlanPayload fields",
);
check(
  "applicable preview shows a diff and explanatory notes",
  js.includes("renderDiffDetails(change)") &&
    js.includes("change.diff") &&
    js.includes("optimize.previewHow") &&
    js.includes("optimize.previewApplicableNote"),
  "the preview must show the diff and explain what applying means",
);
check(
  "nothing is pre-selected after a plan is built",
  js.includes("selectedPaths = new Set();"),
  "the plan preview must start with zero checked boxes",
);
check(
  "a no-change verdict renders the explanation note",
  js.includes('t("optimize.noChanges")') &&
    js.includes("plan.applicable.length === 0 && plan.proposalOnly.length === 0"),
  "an empty plan must explain itself instead of showing empty tables",
);
// module scope, so it cannot load under Node — extract the
// dependency-free functions out of the source text and run them instead.
function extractFunction(source, name) {
  const start = source.indexOf("function " + name + "(");
  if (start === -1) throw new Error("function " + name + " not found in app.js");
  const open = source.indexOf("{", start);
  let i = open + 1;
  let depth = 1;
  let quote = null;
  let lineComment = false;
  let blockComment = false;
  while (i < source.length && depth > 0) {
    const ch = source[i];
    const next = source[i + 1];
    if (lineComment) {
      if (ch === "\n") lineComment = false;
      i += 1;
    } else if (blockComment) {
      if (ch === "*" && next === "/") {
        blockComment = false;
        i += 2;
      } else {
        i += 1;
      }
    } else if (quote) {
      if (ch === "\\") {
        i += 2;
      } else if (ch === quote) {
        quote = null;
        i += 1;
      } else {
        i += 1;
      }
    } else if (ch === "/" && next === "/") {
      lineComment = true;
      i += 2;
    } else if (ch === "/" && next === "*") {
      blockComment = true;
      i += 2;
    } else if (ch === '"' || ch === "'" || ch === "`") {
      quote = ch;
      i += 1;
    } else {
      if (ch === "{") depth += 1;
      if (ch === "}") depth -= 1;
      i += 1;
    }
  }
  if (depth !== 0) throw new Error("unbalanced braces extracting " + name);
  return source.slice(start, i);
}

function loadPure(name) {
  const factory = new Function(extractFunction(js, name) + "\nreturn " + name + ";");
  return factory();
}

const coerceDialogSelection = loadPure("coerceDialogSelection");
check(
  "dialog array resolves to its first entry",
  coerceDialogSelection(["/a", "/b"]) === "/a",
  "got " + JSON.stringify(coerceDialogSelection(["/a", "/b"])),
);
check(
  "dialog bare string passes through",
  coerceDialogSelection("/a") === "/a",
  "got " + JSON.stringify(coerceDialogSelection("/a")),
);
check(
  "dialog cancel (null) stays null",
  coerceDialogSelection(null) === null,
  "got " + JSON.stringify(coerceDialogSelection(null)),
);
check(
  "dialog cancel (undefined) stays null",
  coerceDialogSelection(undefined) === null,
  "got " + JSON.stringify(coerceDialogSelection(undefined)),
);
check(
  "dialog empty array is a cancel",
  coerceDialogSelection([]) === null,
  "got " + JSON.stringify(coerceDialogSelection([])),
);
check(
  "dialog empty string is a cancel",
  coerceDialogSelection("") === null,
  "got " + JSON.stringify(coerceDialogSelection("")),
);

const mapRootError = loadPure("mapRootError");check(
  "empty root refusal maps to root.error.empty",
  JSON.stringify(mapRootError("parse projects root: path is empty")) ===
    JSON.stringify({ key: "root.error.empty", path: null }),
  "got " + JSON.stringify(mapRootError("parse projects root: path is empty")),
);
check(
  "missing root refusal maps to root.error.missing with the path",
  JSON.stringify(mapRootError("parse projects root: projects root does not exist: /nope")) ===
    JSON.stringify({ key: "root.error.missing", path: "/nope" }),
  "got " + JSON.stringify(mapRootError("parse projects root: projects root does not exist: /nope")),
);
check(
  "file root refusal maps to root.error.notDir with the path",
  JSON.stringify(mapRootError("parse projects root: projects root is not a directory: /f.jsonl")) ===
    JSON.stringify({ key: "root.error.notDir", path: "/f.jsonl" }),
  "got " + JSON.stringify(mapRootError("parse projects root: projects root is not a directory: /f.jsonl")),
);
check(
  "downstream opencode refusal is not a root error (shown verbatim)",
  mapRootError("run analyze: no opencode database at /x/opencode.db") === null,
  "got " + JSON.stringify(mapRootError("run analyze: no opencode database at /x/opencode.db")),
);
check(
  "unknown analyze failure passes through unmapped",
  mapRootError("run analyze: boom") === null,
  "got " + JSON.stringify(mapRootError("run analyze: boom")),
);

// A pseudo drop event through the same coercion the tauri://drag-drop
// listener runs: the first payload path becomes the root candidate,
// anything else is ignored without touching root state.
const coerceDropPayload = loadPure("coerceDropPayload");
check(
  "drop listener funnels through coerceDropPayload",
  js.includes("coerceDropPayload(event"),
  "the drag-drop listener bypasses the pinned coercion",
);
check(
  "pseudo drop event resolves to its first path",
  coerceDropPayload({ paths: ["/drop/dir"], position: { x: 1, y: 2 } }) === "/drop/dir",
  "got " + JSON.stringify(coerceDropPayload({ paths: ["/drop/dir"] })),
);
check(
  "bare array drop payload passes through",
  coerceDropPayload(["/a"]) === "/a",
  "got " + JSON.stringify(coerceDropPayload(["/a"])),
);
check(
  "empty drop payload is ignored",
  coerceDropPayload({ paths: [] }) === null &&
    coerceDropPayload({}) === null &&
    coerceDropPayload(null) === null,
  "an empty payload must coerce to null",
);
check(
  "empty first drop path is ignored",
  coerceDropPayload({ paths: [""] }) === null,
  "got " + JSON.stringify(coerceDropPayload({ paths: [""] })),
);

// (10) Slice 3b Task B pure helpers, executed through the same extractor:
// directives parsing, headless-refusal routing, and the plan → apply-item
// mapping the checkboxes feed (proposal-only never becomes an item).
const parseDirectives = loadPure("parseDirectives");
check(
  "directives split per line and trim",
  JSON.stringify(parseDirectives("  keep skills on\n\n  drop this  \n")) ===
    JSON.stringify(["keep skills on", "drop this"]),
  "got " + JSON.stringify(parseDirectives("  keep skills on\n\n  drop this  \n")),
);
check(
  "blank directives vanish",
  JSON.stringify(parseDirectives("  \n \n")) === JSON.stringify([]),
  "got " + JSON.stringify(parseDirectives("  \n \n")),
);
check(
  "missing directives read as empty",
  JSON.stringify(parseDirectives(null)) === JSON.stringify([]) &&
    JSON.stringify(parseDirectives(undefined)) === JSON.stringify([]),
  "null/undefined must parse to []",
);

const isHeadlessRefusal = loadPure("isHeadlessRefusal");
check(
  "interactive-harness refusal routes to the headless notice",
  isHeadlessRefusal("optimize: `optimize` needs a headless harness (opencode)") === true,
  "the backend headless wording must match",
);
check(
  "ordinary failures do not route to the headless notice",
  isHeadlessRefusal("run optimize plan: no analyzed store found") === false &&
    isHeadlessRefusal(null) === false,
  "only the headless wording routes",
);

const isAdvisorMissing = loadPure("isAdvisorMissing");
check(
  "missing-advisor spawn failure routes to the CLI-copy notice",
  isAdvisorMissing("run the headless advisor: launch `opencode run --format json` — is it installed and on PATH?: No such file or directory (os error 2)") === true,
  "the backend spawn wording must match",
);
check(
  "ordinary failures do not route to the missing-advisor notice",
  isAdvisorMissing("run optimize plan: no analyzed store found") === false &&
    isAdvisorMissing(null) === false &&
    isAdvisorMissing("optimize: `optimize` needs a headless harness (opencode)") === false,
  "only the spawn wording routes",
);

const isEmptyPlan = loadPure("isEmptyPlan");
check(
  "empty advisor output routes to the retry notice",
  isEmptyPlan("run optimize plan: empty_plan: the advisor produced no readable text, so no plan file was written") === true,
  "the backend empty_plan wording must match",
);
check(
  "ordinary failures do not route to the empty-plan notice",
  isEmptyPlan("run optimize plan: no analyzed store found") === false &&
    isEmptyPlan(null) === false,
  "only the empty_plan wording routes",
);

// (11) Slice 3b Task B apply side: the inline confirm dialog (never an OS
// dialog), the dry-run → confirm ladder, the frozen pre-disable, and the
// generation display.
const OPTIMIZE_APPLY_IDS = [
  "optimize-apply-button",
  "optimize-copy-cli-button",
  "optimize-cli-command",
  "optimize-result",
  "optimize-dialog-overlay",
  "optimize-dialog",
  "optimize-dialog-title",
  "optimize-dialog-lead",
  "optimize-dialog-paths",
  "optimize-dialog-generation",
  "optimize-dialog-cancel",
  "optimize-dialog-confirm",
];
for (const id of OPTIMIZE_APPLY_IDS) {
  check(
    "index.html carries #" + id,
    html.includes('id="' + id + '"'),
    "no id=\"" + id + "\" in index.html",
  );
}
check(
  "confirm dialog is an inline overlay, not an OS dialog",
  html.includes('role="dialog"') && html.includes('aria-modal="true"'),
  "the dialog must carry role=dialog and aria-modal",
);
check(
  "dialog overlay starts hidden ([hidden] contract)",
  /id="optimize-dialog-overlay"[^>]*hidden/.test(html),
  "the dialog overlay must hide until a dry-run opens it",
);
check(
  "apply button starts disabled (no plan, maybe frozen)",
  /id="optimize-apply-button"[^>]*disabled/.test(html),
  "the apply button must start inert",
);
const OPTIMIZE_APPLY_DICT_KEYS = [
  "optimize.apply",
  "optimize.applying",
  "optimize.selected",
  "optimize.result",
  "optimize.applied",
  "optimize.generation",
  "optimize.generationPending",
  "optimize.dialog.title",
  "optimize.dialog.lead",
  "optimize.dialog.wouldApply",
  "optimize.dialog.backups",
  "optimize.dialog.confirm",
  "optimize.dialog.cancel",
  "optimize.dialog.kept",
  "optimize.notice.frozen",
  "optimize.notice.copied",
  "optimize.copyCli",
];
for (const key of OPTIMIZE_APPLY_DICT_KEYS) {
  check(
    "dictionaries carry " + key + " in en and ja",
    enKeys.includes(key) && jaKeys.includes(key),
    "en: " + enKeys.includes(key) + ", ja: " + jaKeys.includes(key),
  );
}
check(
  "apply runs through apply_optimize with the confirmed/dryRun verdict",
  js.includes('"apply_optimize"') && js.includes("dryRun: true") && js.includes("confirmed: true"),
  "no apply_optimize invoke carrying the dialog verdict",
);
check(
  "dry-run opens the dialog; cancel keeps the plan without IPC",
  js.includes("openOptimizeDialog(preview.applied)") &&
    js.includes("setOptimizeNotice(t(\"optimize.dialog.kept\"))"),
  "the validated would-apply list must feed the dialog, cancel must keep",
);
check(
  "dialog cancels on Escape with initial focus on cancel",
  js.includes('"Escape"') && js.includes("dom.optimizeDialogCancel.focus()"),
  "no Escape path or no cancel-first focus",
);
check(
  "no OS dialog plugin path (inline overlay only)",
  !js.includes("plugin:dialog|confirm") && !js.includes("plugin:dialog|ask"),
  "tauri-plugin-dialog confirm/ask must not appear",
);
check(
  "generation rides textContent into #optimize-generation",
  js.includes('generation.id = "optimize-generation"') && js.includes("textContent"),
  "the generation path must display through textContent",
);
check(
  "apply button pre-disables on the frozen bit",
  js.includes("lastMeta.frozen") && js.includes("dom.optimizeApplyButton.disabled"),
  "no frozen-bit gate on the apply button",
);
check(
  "headless refusal offers a clipboard CLI command",
  js.includes("navigator.clipboard") && js.includes("optimizeCliCommand("),
  "no navigator.clipboard copy path for the headless refusal",
);

// (12) The preview → IPC mapping, executed: only checked applicable rows
// become items (proposal-only never does), and an empty after-text deletes.
const applyInventoryView = loadPure("applyInventoryView");
const invColumns = [
  { key: "kind", label: "kind" },
  { key: "id", label: "surface" },
  { key: "static_tokens", label: "static", numeric: true },
  { key: "uses", label: "uses", numeric: true },
];
const invRows = [
  { kind: "skill", id: "Beta", static_tokens: 500, uses: 0 },
  { kind: "skill", id: "alpha", static_tokens: 1500, uses: 3 },
  { kind: "agent", id: "Gamma", static_tokens: null, uses: 1 },
];
check(
  "inventory text filter matches substring, case-insensitively",
  JSON.stringify(applyInventoryView(invRows, invColumns, { kind: "SKI" }, { column: null, dir: "asc" }).map((r) => r.id)) ===
    JSON.stringify(["Beta", "alpha"]),
  "text filter must be a case-insensitive substring match",
);
check(
  "inventory numeric filter compares with >= and bare equality",
  JSON.stringify(applyInventoryView(invRows, invColumns, { static_tokens: ">=1000" }, { column: null, dir: "asc" }).map((r) => r.id)) ===
    JSON.stringify(["alpha"]) &&
    JSON.stringify(applyInventoryView(invRows, invColumns, { uses: "1" }, { column: null, dir: "asc" }).map((r) => r.id)) ===
    JSON.stringify(["Gamma"]),
  "numeric filters must support >=1000 and =1",
);
check(
  "inventory numeric filter rejects garbage and null values",
  applyInventoryView(invRows, invColumns, { static_tokens: "abc" }, { column: null, dir: "asc" }).length === 0 &&
    applyInventoryView(invRows, invColumns, { static_tokens: "<10000" }, { column: null, dir: "asc" }).map((r) => r.id).join(",") ===
      "Beta,alpha",
  "null numeric values must not match comparisons; garbage matches nothing",
);
check(
  "inventory sorts numeric asc/desc with missing values last",
  JSON.stringify(applyInventoryView(invRows, invColumns, {}, { column: "static_tokens", dir: "desc" }).map((r) => r.id)) ===
    JSON.stringify(["alpha", "Beta", "Gamma"]) &&
    JSON.stringify(applyInventoryView(invRows, invColumns, {}, { column: "static_tokens", dir: "asc" }).map((r) => r.id)) ===
      JSON.stringify(["Beta", "alpha", "Gamma"]),
  "missing values must stay last in both directions",
);
check(
  "inventory sorts text columns case-insensitively and keeps input order on ties",
  JSON.stringify(applyInventoryView(invRows, invColumns, {}, { column: "id", dir: "asc" }).map((r) => r.id)) ===
    JSON.stringify(["alpha", "Beta", "Gamma"]) &&
    JSON.stringify(applyInventoryView(invRows, invColumns, {}, { column: "kind", dir: "asc" }).map((r) => r.id)) ===
      JSON.stringify(["Gamma", "Beta", "alpha"]),
  "text sort must be case-insensitive and stable",
);
check(
  "inventory combines filter and sort",
  JSON.stringify(applyInventoryView(invRows, invColumns, { kind: "skill" }, { column: "static_tokens", dir: "desc" }).map((r) => r.id)) ===
    JSON.stringify(["alpha", "Beta"]),
  "filters apply before sorting",
);

const diffCounts = loadPure("diffCounts");
check(
  "diffCounts counts added and removed lines",
  JSON.stringify(diffCounts([
    { kind: "add", text: "a\n" },
    { kind: "del", text: "b\n" },
    { kind: "same", text: "c\n" },
    { kind: "add", text: "d\n" },
  ])) === JSON.stringify({ added: 2, removed: 1 }),
  "got " + JSON.stringify(diffCounts([{ kind: "add" }, { kind: "del" }])),
);
check(
  "diffCounts tolerates a missing diff",
  JSON.stringify(diffCounts(undefined)) === JSON.stringify({ added: 0, removed: 0 }),
  "got " + JSON.stringify(diffCounts(undefined)),
);

const buildApplyItems = loadPure("buildApplyItems");
const fixturePlan = {
  applicable: [
    { path: "/cfg/a", expectedSha256: "h1", beforeText: "x", afterText: "y" },
    { path: "/cfg/b", expectedSha256: "h2", beforeText: "x", afterText: "" },
  ],
  proposalOnly: [{ path: "/cfg/c", reason: "r", line: 1 }],
};
check(
  "checked applicable rows become IPC items",
  JSON.stringify(buildApplyItems(fixturePlan, ["/cfg/a"])) ===
    JSON.stringify([{ path: "/cfg/a", expectedSha256: "h1", newBody: "y" }]),
  "got " + JSON.stringify(buildApplyItems(fixturePlan, ["/cfg/a"])),
);
check(
  "empty after-text maps to a deletion (null body)",
  JSON.stringify(buildApplyItems(fixturePlan, ["/cfg/b"])) ===
    JSON.stringify([{ path: "/cfg/b", expectedSha256: "h2", newBody: null }]),
  "got " + JSON.stringify(buildApplyItems(fixturePlan, ["/cfg/b"])),
);
check(
  "unchecked and proposal-only paths never become items",
  JSON.stringify(buildApplyItems(fixturePlan, ["/cfg/c", "/cfg/nope"])) ===
    JSON.stringify([]),
  "got " + JSON.stringify(buildApplyItems(fixturePlan, ["/cfg/c", "/cfg/nope"])),
);

const optimizeCliCommand = loadPure("optimizeCliCommand");
check(
  "CLI hint carries the scope when one is set",
  optimizeCliCommand("project:web") === "saniwalens optimize --apply --scope project:web",
  "got " + JSON.stringify(optimizeCliCommand("project:web")),
);
check(
  "CLI hint omits an empty scope",
  optimizeCliCommand("  ") === "saniwalens optimize --apply" &&
    optimizeCliCommand(null) === "saniwalens optimize --apply",
  "got " + JSON.stringify(optimizeCliCommand("  ")),
);

// (13) Slice 3b Task C cleanup screen: the rail導線 into the saved
// plans/backups list, the explicit-only sweep (keep newest per area), and
// the dictionary keys. Deletion targets follow the Task A pin (the sweep
// keeps what the listing shows, newest first); the window only passes keep.
const CLEANUP_IDS = [
  "cleanup-open-button",
  "cleanup-panel",
  "cleanup-back-button",
  "cleanup-keep",
  "cleanup-refresh-button",
  "cleanup-sweep-button",
  "cleanup-notice",
  "cleanup-plans",
  "cleanup-backups",
  "cleanup-result",
];
for (const id of CLEANUP_IDS) {
  check(
    "index.html carries #" + id,
    html.includes('id="' + id + '"'),
    "no id=\"" + id + "\" in index.html",
  );
}
check(
  "cleanup panel starts hidden ([hidden] contract)",
  /id="cleanup-panel"[^>]*hidden/.test(html),
  "the cleanup panel must hide until the rail導線 opens it",
);
const CLEANUP_DICT_KEYS = [
  "cleanup.open",
  "cleanup.title",
  "cleanup.plans",
  "cleanup.backups",
  "cleanup.empty",
  "cleanup.keep",
  "cleanup.refresh",
  "cleanup.sweep",
  "cleanup.sweeping",
  "cleanup.notice.busy",
  "cleanup.notice.keep",
  "cleanup.result",
  "cleanup.removed",
  "cleanup.kept",
  "cleanup.skipped",
  "head.size",
  "head.modified",
];
for (const key of CLEANUP_DICT_KEYS) {
  check(
    "dictionaries carry " + key + " in en and ja",
    enKeys.includes(key) && jaKeys.includes(key),
    "en: " + enKeys.includes(key) + ", ja: " + jaKeys.includes(key),
  );
}
check(
  "cleanup list reads through get_cleanup",
  js.includes('"get_cleanup"'),
  "no get_cleanup invoke",
);
check(
  "cleanup sweep runs through run_cleanup_keep with keep",
  js.includes('"run_cleanup_keep"') && js.includes("{ keep }"),
  "no run_cleanup_keep invoke carrying the keep count",
);
check(
  "cleanup panel toggles through [hidden]",
  js.includes("dom.cleanupPanel.hidden = false") && js.includes("dom.cleanupPanel.hidden = true"),
  "the rail導線 must show/hide #cleanup-panel, never remove it",
);
check(
  "leaving the panel through a tab returns to the live view",
  js.includes("showingCleanup"),
  "no showingCleanup guard on the tab path",
);
check(
  "cleanup lists reuse dataTable with textContent hygiene",
  js.includes("renderCleanupPanel()") && !/renderCleanup[\s\S]{0,2000}?\.innerHTML/.test(js),
  "the cleanup list must render through dataTable, never innerHTML",
);
check(
  "cleanup sweep is explicit-only (button click, never on list load)",
  js.includes("onCleanupSweepClick") && !/loadCleanup[\s\S]{0,400}?run_cleanup_keep/.test(js),
  "the sweep must run only from its button handler, not from the listing path",
);

// (14) The keep-count parsing, executed: empty means the default, a
// non-negative integer passes through, anything else refuses (null) so the
// sweep never runs on a misread count.
const parseKeepInput = loadPure("parseKeepInput");
check(
  "empty keep reads as the default 3",
  parseKeepInput("") === 3 && parseKeepInput(null) === 3,
  "got " + JSON.stringify([parseKeepInput(""), parseKeepInput(null)]),
);
check(
  "non-negative keep integers pass through",
  parseKeepInput("0") === 0 && parseKeepInput("5") === 5,
  "got " + JSON.stringify([parseKeepInput("0"), parseKeepInput("5")]),
);
check(
  "non-numeric keep refuses instead of sweeping wide",
  parseKeepInput("abc") === null && parseKeepInput("-1") === null && parseKeepInput("2.5") === null,
  "got " + JSON.stringify([parseKeepInput("abc"), parseKeepInput("-1"), parseKeepInput("2.5")]),
);

// (15) PBI 13 SQL tab wiring: the 11th rail tab renders a query panel, not
// a get_view response. The schema preload and the run both ride dedicated
// IPC commands; results reuse dataTable with textContent hygiene. The panel
// renders dynamically into the shared view stage (uniform tab behavior), so
// element ids are pinned as js string literals, not static HTML.
for (const id of ["sql-query", "sql-run", "sql-schema", "sql-results"]) {
  check(
    "app.js creates #" + id,
    js.includes('"' + id + '"'),
    'no "' + id + '" literal in app.js',
  );
}
check(
  "sql tab loads its panel without get_view",
  js.includes('activeView === "sql"'),
  "no sql branch in the view loader",
);
check(
  "schema preload rides get_sql_schema",
  js.includes('invoke("get_sql_schema"'),
  "no get_sql_schema invoke",
);
check(
  "query runs ride run_sql_query",
  js.includes('invoke("run_sql_query"'),
  "no run_sql_query invoke",
);
const SQL_DICT_KEYS = [
  "tabs.sql",
  "sql.headType",
  "sql.headName",
  "sql.queryLabel",
  "sql.run",
  "sql.schemaTitle",
  "sql.schemaHint",
  "sql.emptyQuery",
  "sql.rowCount",
  "sql.truncated",
];
for (const key of SQL_DICT_KEYS) {
  check(
    "dictionaries carry " + key + " in en and ja",
    enKeys.includes(key) && jaKeys.includes(key),
    "en: " + enKeys.includes(key) + ", ja: " + jaKeys.includes(key),
  );
}
check(
  "renderSqlPanel is defined and registered",
  definedRenders.has("renderSqlPanel") &&
    /sql:\s*renderSqlPanel/.test(js),
  "no VIEW_RENDERERS sql entry pointing at a defined renderSqlPanel",
);
check(
  "sql results reuse dataTable with textContent hygiene",
  js.includes("renderSqlPanel(") && !/renderSqlPanel[\s\S]{0,2000}?\.innerHTML/.test(js),
  "the sql panel must render through dataTable, never innerHTML",
);
check(
  "query input is read as text, never parsed as HTML",
  !/sqlQuery[\s\S]{0,400}?\.innerHTML/.test(js),
  "the query box must flow through value/textContent only",
);

// (16) PBI 15 config tab wiring: the 12th rail tab renders the config.toml
// editor, not a get_view response. Reads ride get_config, saves ride
// save_config (both through the PBI-10 shared lib path backend-side);
// refusals classify into dictionary copy via mapConfigError while the form
// and its draft survive in a notice. Like the SQL panel it renders
// dynamically into the shared view stage, so element ids are pinned as js
// string literals, not static HTML.
for (const id of ["config-harness", "config-language", "config-name", "config-add", "config-save", "config-notice"]) {
  check(
    "app.js creates #" + id,
    js.includes('"' + id + '"'),
    'no "' + id + '" literal in app.js',
  );
}
check(
  "config tab loads its editor without get_view",
  js.includes('activeView === "config"'),
  "no config branch in the view loader",
);
check(
  "reads ride get_config",
  js.includes('invoke("get_config"'),
  "no get_config invoke",
);
check(
  "saves ride save_config with the draft fields",
  js.includes('invoke("save_config"') && js.includes("defaultHarness:") && js.includes("profiles,"),
  "no save_config invoke carrying the draft",
);
const CONFIG_DICT_KEYS = [
  "tabs.config",
  "config.title",
  "config.description",
  "config.defaultHarness",
  "config.language",
  "config.profiles",
  "config.noProfiles",
  "config.profileName",
  "config.profileHarness",
  "config.profileAdd",
  "config.invalidName",
  "config.save",
  "config.saving",
  "config.saved",
  "config.saveFailed",
  "config.path",
  "config.pathMissing",
  "config.error.invalidHarness",
  "config.error.invalidLanguage",
  "config.error.invalidProfile",
  "config.error.frozen",
];
for (const key of CONFIG_DICT_KEYS) {
  check(
    "dictionaries carry " + key + " in en and ja",
    enKeys.includes(key) && jaKeys.includes(key),
    "en: " + enKeys.includes(key) + ", ja: " + jaKeys.includes(key),
  );
}
check(
  "renderConfigPanel is defined and registered",
  definedRenders.has("renderConfigPanel") &&
    /config:\s*renderConfigPanel/.test(js),
  "no VIEW_RENDERERS config entry pointing at a defined renderConfigPanel",
);
check(
  "config panel builds DOM without innerHTML",
  js.includes("renderConfigPanel(") && !/renderConfigPanel[\s\S]{0,8000}?\.innerHTML/.test(js),
  "the config panel must build through el/appendChild, never innerHTML",
);
check(
  "config inputs flow through value/textContent, never innerHTML",
  !/configDraft[\s\S]{0,400}?\.innerHTML/.test(js) &&
    !/configEls[\s\S]{0,400}?\.innerHTML/.test(js),
  "the draft and its refs must stay in value/textContent",
);
check(
  "a refused save keeps the form (notice, not the error panel)",
  js.includes("setConfigNotice(key ? t(key)"),
  "a refused save must land in the panel notice, keeping the draft",
);

// The draft mapping and the refusal classifier, executed through the same
// extractor: the draft defaults, sorts, and falls back to the resolved
// values; the classifier keys the shared ConfigUpdateError wording.
const configDraftFromResponse = loadPure("configDraftFromResponse");
check(
  "missing file drafts the resolved defaults with no rows",
  JSON.stringify(configDraftFromResponse({
    exists: false,
    path: "/cfg/config.toml",
    defaultHarness: null,
    language: null,
    profiles: {},
    resolvedDefaultHarness: "claude",
    resolvedLanguage: "en",
  })) ===
    JSON.stringify({
      path: "/cfg/config.toml",
      defaultHarness: "claude",
      language: "en",
      profiles: [],
      newName: "",
      newHarness: "claude",
    }),
  "got " + JSON.stringify(configDraftFromResponse({ exists: false, path: "/cfg/config.toml", defaultHarness: null, language: null, profiles: {}, resolvedDefaultHarness: "claude", resolvedLanguage: "en" })),
);
check(
  "file values win and profiles sort by name",
  JSON.stringify(configDraftFromResponse({
    exists: true,
    path: "/cfg/config.toml",
    defaultHarness: "opencode",
    language: "ja",
    profiles: { work: { harness: "claude" }, home: { harness: null } },
    resolvedDefaultHarness: "claude",
    resolvedLanguage: "en",
  }).profiles) ===
    JSON.stringify([
      { name: "home", harness: "claude" },
      { name: "work", harness: "claude" },
    ]),
  "got " + JSON.stringify(configDraftFromResponse({ profiles: { work: { harness: "claude" }, home: { harness: null } } }).profiles),
);
const mapConfigError = loadPure("mapConfigError");
check(
  "unknown harness refusal maps to config.error.invalidHarness",
  mapConfigError("save config: unknown harness 'borg' (claude | opencode | kilocode)") ===
    "config.error.invalidHarness",
  "got " + JSON.stringify(mapConfigError("save config: unknown harness 'borg' (claude | opencode | kilocode)")),
);
check(
  "unknown language refusal maps to config.error.invalidLanguage",
  mapConfigError("save config: unknown language 'fr' (en | ja)") === "config.error.invalidLanguage",
  "got " + JSON.stringify(mapConfigError("save config: unknown language 'fr' (en | ja)")),
);
check(
  "invalid profile refusal maps to config.error.invalidProfile",
  mapConfigError("save config: invalid profile name 'bad name': use ASCII alphanumerics, '-' or '_' only") ===
    "config.error.invalidProfile",
  "got " + JSON.stringify(mapConfigError("save config: invalid profile name 'bad name'")),
);
check(
  "frozen refusal maps to config.error.frozen",
  mapConfigError("save config: mutations are disabled (frozen mode): refusing to save") ===
    "config.error.frozen",
  "got " + JSON.stringify(mapConfigError("save config: mutations are disabled (frozen mode): refusing to save")),
);
check(
  "missing location maps to config.pathMissing",
  mapConfigError("save config: no config file location (no XDG_CONFIG_HOME or HOME)") ===
    "config.pathMissing",
  "got " + JSON.stringify(mapConfigError("save config: no config file location")),
);
check(
  "unknown failures pass through unmapped (shown verbatim)",
  mapConfigError("save config: boom") === null &&
    mapConfigError("load config: boom") === null,
  "only the shared refusal wording routes, got " + JSON.stringify([mapConfigError("save config: boom")]),
);

// (17) PBI 14 export wiring: the rail導線 into the redacted bundle
// download. The window only picks the destination through the native save
// dialog (dialog:allow-save) and passes it to save_export_bundle; the bundle
// value itself is the PBI-11 CLI builder's, so cancel must leave every bit
// of state untouched and refusals classify into dictionary copy.
for (const id of ["export-open-button", "export-notice"]) {
  check(
    "index.html carries #" + id,
    html.includes('id="' + id + '"'),
    "no id=\"" + id + '" in index.html',
  );
}
check(
  "export button carries the dictionary label",
  /id="export-open-button"[^>]*data-i18n="export\.open"/.test(html),
  "the export button must render through data-i18n, never a hardcoded label",
);
check(
  "export notice starts hidden ([hidden] contract)",
  /id="export-notice"[^>]*hidden/.test(html),
  "the export notice must hide until a bundle lands",
);
const EXPORT_DICT_KEYS = [
  "export.open",
  "export.saved",
  "export.saveFailed",
  "export.noStore",
];
for (const key of EXPORT_DICT_KEYS) {
  check(
    "dictionaries carry " + key + " in en and ja",
    enKeys.includes(key) && jaKeys.includes(key),
    "en: " + enKeys.includes(key) + ", ja: " + jaKeys.includes(key),
  );
}
check(
  "export runs through save_export_bundle with the picked path",
  js.includes('"save_export_bundle"') && js.includes("path: picked"),
  "no save_export_bundle invoke carrying the dialog destination",
);
check(
  "export reaches the dialog save path",
  js.includes("dialog.save") && js.includes("plugin:dialog|save"),
  "neither the bridge dialog.save nor the plugin:dialog|save fallback",
);
check(
  "save dialog suggests the harness-dated bundle name",
  js.includes("exportBundleFileName(lastMeta"),
  "the save dialog must open on the default bundle file name",
);
check(
  "save dialog passes options through the plugin command shape",
  js.includes('"plugin:dialog|save", { options }'),
  "the save fallback must wrap args as { options } like the open one",
);
check(
  "export without a store guides to Analyze, never to the dialog",
  js.includes("!lastMeta.storeExists") && js.includes('t("export.noStore")'),
  "a missing store must refuse before the save dialog opens",
);
check(
  "save cancel leaves export state untouched",
  /const picked = coerceDialogSelection\(selection\);\s*\n\s*if \(picked === null\) return;/.test(js),
  "cancel must return before the IPC, exactly like the root picker",
);
check(
  "export notice re-renders on a language switch",
  js.includes("renderExportNotice()") && js.includes("setLang"),
  "the saved-path notice must follow the live language",
);

// The default file name and the refusal classifier, executed through the
// same extractor: harness + date shape, missing-store routing, verbatim
// fallback for I/O failures (the path stays visible).
const exportBundleFileName = loadPure("exportBundleFileName");
check(
  "bundle file names the harness and the date with a json suffix",
  exportBundleFileName("opencode", new Date(2026, 11, 8)) === "saniwalens-opencode-2026-12-08.json",
  "got " + JSON.stringify(exportBundleFileName("opencode", new Date(2026, 11, 8))),
);
check(
  "bundle file name falls back to the default harness",
  exportBundleFileName(null, new Date(2026, 0, 2)) === "saniwalens-claude-2026-01-02.json" &&
    exportBundleFileName("", new Date(2026, 0, 2)) === "saniwalens-claude-2026-01-02.json",
  "got " + JSON.stringify(exportBundleFileName(null, new Date(2026, 0, 2))),
);
check(
  "bundle file name sanitizes harness metacharacters",
  exportBundleFileName("a/b?c", new Date(2026, 5, 1)) === "saniwalens-a-b-c-2026-06-01.json",
  "got " + JSON.stringify(exportBundleFileName("a/b?c", new Date(2026, 5, 1))),
);
const mapExportError = loadPure("mapExportError");
check(
  "missing store refusal maps to export.noStore",
  mapExportError("save export: no analyzed store for harness 'claude'") === "export.noStore",
  "got " + JSON.stringify(mapExportError("save export: no analyzed store")),
);
check(
  "destination failures pass through unmapped (the path stays visible)",
  mapExportError("save export: permission denied (os error 13)") === null &&
    mapExportError("save export: path is empty") === null,
  "only the missing-store wording routes, got " + JSON.stringify(mapExportError("save export: boom")),
);

// (18) PBI 16 rollback wiring: the cleanup panel lists each backup
// generation with a Restore button; a restore previews (dry_run) into an
// inline dialog carrying the would-restore list plus the explicit
// external-drift checkbox, and the real restore runs on confirm only. The
// transaction is the PBI-12 lib path backend-side (rollback_optimize);
// cancel never reaches the IPC and the generation stays.
for (
  const id of [
    "rollback-dialog-overlay",
    "rollback-dialog-lead",
    "rollback-dialog-paths",
    "rollback-dialog-generation",
    "rollback-dialog-external",
    "rollback-dialog-cancel",
    "rollback-dialog-confirm",
  ]
) {
  check(
    "index.html carries #" + id,
    html.includes('id="' + id + '"'),
    'no id="' + id + '" in index.html',
  );
}
check(
  "rollback dialog carries the dictionary labels",
  /id="rollback-dialog-overlay"[^]*data-i18n="cleanup\.dialog\.title"/.test(html) &&
    html.includes('data-i18n="cleanup.dialog.wouldRestore"') &&
    html.includes('data-i18n="cleanup.dialog.external"'),
  "the rollback dialog must render through data-i18n, never hardcoded labels",
);
check(
  "cleanup backups rows carry a Restore button",
  js.includes("rollback-restore-button") && js.includes('t("cleanup.restore")'),
  "no rollback-restore-button class with the dictionary label",
);
check(
  "restores preview through rollback_optimize dryRun",
  js.includes('invoke("rollback_optimize"') && js.includes("dryRun: true"),
  "no rollback_optimize preview invoke carrying dryRun",
);
check(
  "confirm carries the external checkbox verdict",
  js.includes("confirmExternal:") && js.includes("rollback-dialog-external"),
  "no confirmExternal wiring from the dialog checkbox",
);
check(
  "a refused restore keeps the panel (notice, not the error panel)",
  js.includes("onRollbackPreviewClick") && js.includes("setCleanupNotice("),
  "a refused restore must land in the panel notice, keeping the list",
);
const ROLLBACK_DICT_KEYS = [
  "optimize.stageRollback",
  "cleanup.restore",
  "cleanup.dialog.title",
  "cleanup.dialog.lead",
  "cleanup.dialog.wouldRestore",
  "cleanup.dialog.external",
  "cleanup.dialog.confirm",
  "cleanup.dialog.cancel",
  "cleanup.dialog.kept",
  "cleanup.restored",
];
for (const key of ROLLBACK_DICT_KEYS) {
  check(
    "dictionaries carry " + key + " in en and ja",
    enKeys.includes(key) && jaKeys.includes(key),
    "en: " + enKeys.includes(key) + ", ja: " + jaKeys.includes(key),
  );
}
check(
  "stageLabel arms the rollback stage",
  js.includes('"optimize-rollback"') && js.includes('t("optimize.stageRollback")'),
  'no "optimize-rollback" stage wired to the dictionary copy',
);
check(
  "restore buttons go inert while frozen or running",
  js.includes("updateRollbackButtons()") && js.includes("rollbackRunning"),
  "no inert wiring for the restore buttons on frozen/running",
);
check(
  "rollback render builds DOM without innerHTML",
  js.includes("renderRollbackRows(") && !/renderRollbackRows[\s\S]{0,4000}?\.innerHTML/.test(js),
  "the rollback rows must build through el/appendChild, never innerHTML",
);

for (const line of passes) console.log(line);
if (failures.length > 0) {
  for (const line of failures) console.error(line);
  console.error(
    "smoke-gui-wiring: " + failures.length + " check(s) failed, " +
    passes.length + " passed",
  );
  process.exit(1);
}
console.log("smoke-gui-wiring: all " + passes.length + " checks passed");
