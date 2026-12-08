// CP932 gate over the desktop GUI's ja literals (Tauri GUI Slice 1,
// 2026-12-04). gui/dist/app.js is an ES module bound to window.__TAURI__, so
// like web's boot.js it cannot be imported under Node: the gate reads its ja
// literals out of the source text with the same double-quoted extraction
// (guiSourceEntries in cp932-check.mjs, the tiny-fix t1 precedent), checks
// them with the shared checker, and pins a per-family floor under the single
// `gui` family so copy silently vanishing from the in-page dictionary fails
// the gate instead of quietly shrinking it. The failure path is pinned
// permanently by the violating fixture below, in the idiom of
// cp932-fixture.test.mjs. Registered in web-check.mjs.
import test from "node:test";
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";

import {
  findCp932Violations,
  formatCp932Row,
  guiSourceEntries,
  jaFamilyCounts,
} from "./cp932-check.mjs";

const appUrl = new URL("../../gui/dist/app.js", import.meta.url);
const fixtureUrl = new URL("./fixtures/cp932-violating-gui.app.js", import.meta.url);

// Per-family floor for the gui walk, pinned to the current count of ja
// literals in gui/dist/app.js (same floors idiom as cp932.test.mjs's
// JA_FAMILY_MINIMUMS). Adding ja copy only grows the family past the floor;
// lower it only in the same change that deliberately removes copy below it.
const GUI_FAMILY_MINIMUMS = {
  gui: 227,
};

function guiFamilyShortfalls(counts) {
  return Object.entries(GUI_FAMILY_MINIMUMS).flatMap(([family, minimum]) => {
    const count = counts[family] ?? 0;
    return count < minimum ? [`${family} ${count} < ${minimum}`] : [];
  });
}

test("a planted U+2014 in a gui-shaped source fails the gate naming key and character", async () => {
  const source = await readFile(fixtureUrl, "utf8");
  const rows = findCp932Violations(guiSourceEntries(source));
  assert.deepEqual(rows, [
    { key: "gui.L8", char: "—", codePoint: "U+2014" },
  ]);
  // The failure output must name where the copy lives and which character
  // broke the rule, exactly like the i18n walk's fixture pin.
  const failureMessage = rows.map(formatCp932Row).join(", ");
  assert.ok(failureMessage.includes("gui.L8"), failureMessage);
  assert.ok(failureMessage.includes("—"), failureMessage);
  assert.ok(failureMessage.includes("U+2014"), failureMessage);
});

test("the real gui app.js ja literals are extracted and CP932-clean", async () => {
  const source = await readFile(appUrl, "utf8");
  const entries = guiSourceEntries(source);
  // Extraction honesty: known ja copy must be present, so a regression that
  // extracts nothing (a quote-style drift to single quotes or templates)
  // fails here rather than passing vacuously.
  const values = entries.map(([, value]) => value);
  for (const copy of ["解析", "ハーネス", "ストアがまだありません"]) {
    assert.ok(values.includes(copy), `gui/dist app.js ja literal not extracted: ${copy}`);
  }
  const rows = findCp932Violations(entries);
  assert.deepEqual(
    rows,
    [],
    `gui/dist/app.js ja literals contain non-CP932 characters or non-string walk targets: ${rows.map(formatCp932Row).join(", ")}`,
  );
});

test("a family below its floor or vanished fails the guard (reduced synthetic)", () => {
  // Fixture idiom of cp932.test.mjs's reduced walk: a shrunken gui walk list
  // must be reported against the floor, not pass as "still encodable".
  const counts = jaFamilyCounts(guiSourceEntries('const a = "テスト";'));
  assert.deepEqual(counts, { gui: 1 });
  assert.deepEqual(guiFamilyShortfalls(counts), [`gui 1 < ${GUI_FAMILY_MINIMUMS.gui}`]);
  assert.deepEqual(guiFamilyShortfalls({}), [`gui 0 < ${GUI_FAMILY_MINIMUMS.gui}`]);
});

test("the gui family meets its pinned minimum count", async () => {
  const source = await readFile(appUrl, "utf8");
  const shortfalls = guiFamilyShortfalls(jaFamilyCounts(guiSourceEntries(source)));
  assert.deepEqual(
    shortfalls,
    [],
    `gui families below their pinned minimum: ${shortfalls.join(", ")}`,
  );
});
