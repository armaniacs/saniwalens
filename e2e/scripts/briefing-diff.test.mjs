// Unit tests for the briefing-edit helpers (PBI 2026-12-03-01): the pure
// row-diff summary and the all-headings-lost check the optimize screen feeds
// the generated briefing and the applied draft into. Imports the real asset
// directly — briefing-diff.js is pure ESM with no DOM or sibling imports, so
// Node loads it and there is exactly one source of truth (same pattern as
// elapsed.test.mjs, which imports i18n.js).
import test from "node:test";
import assert from "node:assert/strict";

const diffUrl = new URL("../../src/web/assets/briefing-diff.js", import.meta.url);
const { BRIEFING_DIFF_MAX_LINES, summarizeLineDiff, lostAllBriefingHeadings } = await import(
  diffUrl
);

test("the line cap is exactly 1000 lines", () => {
  // The e2e suite renders the summary through this constant; the cap tests
  // below cross the boundary relative to it, so the contract is one number.
  assert.equal(BRIEFING_DIFF_MAX_LINES, 1000);
});

test("counts kept lines as a multiset, not an alignment", () => {
  const base = ["## A", "- x", "", "## B", "- y"].join("\n");
  // "- x" reappears and a duplicate "- y" is added: kept counts each against
  // the base's own multiplicities.
  const diff = summarizeLineDiff(base, ["## A", "- y", "- y"].join("\n"));
  assert.deepEqual(diff, { added: 1, removed: 3, capped: false });
});

test("identical texts diff to zero on both sides", () => {
  assert.deepEqual(summarizeLineDiff("a\nb", "a\nb"), {
    added: 0,
    removed: 0,
    capped: false,
  });
});

test("crossing the injected max degrades to count-only arithmetic", () => {
  // The cap exists so a huge pasted text cannot push the summary into
  // quadratic work; past it the summary only compares line counts, and the
  // UI notes that the numbers are a plain count. Injected max keeps the
  // fixture tiny: 4 lines vs 5 crosses max 4.
  const base = ["1", "2", "3", "4"].join("\n");
  const edit = ["1", "2", "3", "5", "6"].join("\n");
  assert.deepEqual(summarizeLineDiff(base, edit, { max: 4 }), {
    added: 1,
    removed: 0,
    capped: true,
  });
});

test("crossing the default cap needs no injected max", () => {
  const lines = (n) => Array.from({ length: n }, (_, i) => `line ${i}`).join("\n");
  // One line over the cap on either side is enough, and the count-only
  // fallback reports the raw length difference in the right direction.
  const over = summarizeLineDiff(
    lines(BRIEFING_DIFF_MAX_LINES),
    lines(BRIEFING_DIFF_MAX_LINES + 1),
  );
  assert.deepEqual(over, { added: 1, removed: 0, capped: true });
  const atCap = summarizeLineDiff(lines(BRIEFING_DIFF_MAX_LINES), lines(BRIEFING_DIFF_MAX_LINES));
  assert.equal(atCap.capped, false);
  // Content differences past the cap are invisible: only lengths compare.
  const blind = summarizeLineDiff(
    lines(BRIEFING_DIFF_MAX_LINES),
    `line 0\n${lines(BRIEFING_DIFF_MAX_LINES)}`,
  );
  assert.deepEqual(blind, { added: 1, removed: 0, capped: true });
});

test("a generated briefing without ## headings never warns", () => {
  // Nothing to lose: the warning must stay silent even when the edit wipes
  // every line the generated text had.
  const base = ["# saniwalens analysis", "no sections here"].join("\n");
  assert.equal(lostAllBriefingHeadings(base, ""), false);
  assert.equal(lostAllBriefingHeadings(base, "completely different text"), false);
  assert.equal(lostAllBriefingHeadings("", "## invented"), false);
});

test("losing every generated ## heading warns; keeping one does not", () => {
  const base = ["## Current state", "- a", "", "## Orders", "- none"].join("\n");
  assert.equal(lostAllBriefingHeadings(base, "no headings left"), true);
  assert.equal(lostAllBriefingHeadings(base, ""), true);
  // Trimmed whole-line match: indentation and surrounding spaces still count.
  assert.equal(lostAllBriefingHeadings(base, "  ## Orders  "), false);
  assert.equal(lostAllBriefingHeadings(base, "## Current state"), false);
});
