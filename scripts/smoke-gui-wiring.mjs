// Static wiring smoke for the Tauri GUI frontend (Slice 2, Task D).
//
// What this is: a stand-in for opening the real window. It cross-checks
// gui/dist/index.html against gui/dist/app.js with node stdlib only:
// every one of the 10 views must have a tab button, a VIEWS entry, a
// VIEW_RENDERERS entry pointing at a defined render function, and an
// en/ja tabs.* label; and the trend view must keep its inline-SVG chart
// path (renderTrend -> renderTrendChart -> .chart-svg via
// createElementNS, no libraries, no CDN, no build step).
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

// (1) Tab buttons in index.html: all 10 present exactly once, no extras.
const tabViews = [...html.matchAll(/data-view="([a-z]+)"/g)].map((m) => m[1]);
check(
  "index.html has all 10 data-view tabs",
  JSON.stringify(tabViews) === JSON.stringify(EXPECTED_VIEWS),
  "found [" + tabViews.join(", ") + "]",
);

// (2) VIEWS array in app.js matches the same 10.
const viewsMatch = js.match(/const VIEWS = \[([^\]]*)\]/);
const viewsList = viewsMatch
  ? [...viewsMatch[1].matchAll(/"([a-z]+)"/g)].map((m) => m[1])
  : [];
check(
  "app.js VIEWS lists all 10 views",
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

// (4) en/ja dictionary key symmetry, with tabs.* labels for all 10.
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
