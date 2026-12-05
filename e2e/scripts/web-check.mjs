// Zero-dependency gate for the buildless web assets (PBI 08):
//   1. syntax-check every src/web/assets/*.js through
//      `node --input-type=module --check` on stdin (a child process per file,
//      no package.json is ever added under src/web/assets),
//   2. run the node:test suites under e2e/scripts (keyDiff unit tests, real
//      i18n en/ja parity, junitagg parser, first-paint, elapsed format).
// No browser, no npm dependencies: Node standard library only, so `npm run
// web-check` needs no install and finishes in seconds. The loop lives here
// instead of in a shell snippet so Windows needs no shell-specific syntax.
import { spawnSync } from "node:child_process";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const repoRoot = fileURLToPath(new URL("../../", import.meta.url));
const assetsDir = join(repoRoot, "src", "web", "assets");
const assetFiles = readdirSync(assetsDir)
  .filter((name) => name.endsWith(".js"))
  .sort();

let failed = false;
for (const name of assetFiles) {
  const result = spawnSync(
    process.execPath,
    ["--input-type=module", "--check"],
    { input: readFileSync(join(assetsDir, name)), encoding: "utf8" },
  );
  if (result.status !== 0) {
    failed = true;
    console.error(`[web-check] syntax check failed: ${name}\n${result.stderr}`);
  }
}
if (failed) process.exit(1);
console.log(`[web-check] syntax ok for ${assetFiles.length} assets`);

const testFiles = [
  "keydiff.test.mjs",
  "i18n-parity.test.mjs",
  // junit aggregate core + pinned real-output shape (PBI 06). Fixture-based,
  // no live junit.xml needed, so they are safe before npm ci.
  "junitagg.test.mjs",
  "junit-shape.test.mjs",
  // First-paint measurement (PBI 07): imports helpers/first-paint.ts, which
  // holds no runtime imports. --experimental-strip-types is default-on since
  // Node 23.6 and accepted as a no-op later; on Node 22.6-23.5 it is what
  // makes the .ts import load at all.
  "first-paint.test.mjs",
  // Health-banner elapsed display (PBI 2026-12-01-04): imports the real
  // i18n.js asset for the pure elapsed formatter.
  "elapsed.test.mjs",
  // Briefing-edit helpers (PBI 2026-12-03-01): imports the real pure
  // briefing-diff.js asset for the row-diff and headings-lost branches.
  "briefing-diff.test.mjs",
  // CP932 encodability of the ja i18n values (PBI 2026-12-03-03): the pure
  // checker plus the real dictionary, backed by the generated range table.
  "cp932.test.mjs",
  // The same gate's failure path, pinned against a deliberately violating
  // i18n fixture (PBI 2026-12-03-06) so a ja violation failing web-check
  // with its key and character named is a permanent assertion, not a
  // one-off manual edit.
  "cp932-fixture.test.mjs",
  // The gate's gui/dist walk (Tauri GUI Slice 1, 2026-12-04): the desktop
  // app.js ja literals, extracted from source text (the boot.js t1
  // precedent), with the failure path pinned against a violating fixture.
  "cp932-gui.test.mjs",
  // The gui/dist dictionary key symmetry (Tauri GUI Slice 2 tiny-fix g8,
  // 2026-12-04): en/ja key-name parity by set, which the CP932 family
  // floor cannot see. Same source-text extraction idiom as the gui walk.
  "gui-parity.test.mjs",
].map((name) => fileURLToPath(new URL(name, import.meta.url)));
const tests = spawnSync(process.execPath, ["--experimental-strip-types", "--test", ...testFiles], {
  stdio: "inherit",
});
if (tests.status !== 0) {
  console.error(
    "[web-check] node:test suite (keydiff, i18n parity, junitagg, first-paint, elapsed, briefing-diff, cp932, cp932 fixture, cp932 gui, gui parity) failed",
  );
  process.exit(tests.status ?? 1);
}
console.log(
  "[web-check] node:test suite (keydiff, i18n parity, junitagg, first-paint, elapsed, briefing-diff, cp932, cp932 fixture, cp932 gui, gui parity) ok",
);
