// Unit tests for the CP932 encodability gate (PBI 2026-12-03-03): the pure
// checker that web-check runs over every ja i18n value. Node's TextEncoder is
// UTF-8-only and TextDecoder('shift_jis') only decodes, so the checker works
// from a generated range table (cp932-generate.mjs, sourced from the WHATWG
// index-jis0208.txt). These tests pin both directions — every violation is
// reported with its key and code point, allowed copy (kanji, kana, halfwidth
// kana, CP932 symbols) passes — plus the table's integrity and the real
// dictionary's cleanliness (same import-the-real-asset pattern as
// i18n-parity.test.mjs).
import test from "node:test";
import assert from "node:assert/strict";

import { findCp932Violations, CP932_RANGES } from "./cp932-check.mjs";

test("reports a violating key with the character and its code point", () => {
  // U+2014 em dash: the house charset rule's canonical outside character
  // (U+2015 horizontal bar is the sanctioned stand-in).
  assert.deepEqual(findCp932Violations([["k", "a—b"]]), [
    { key: "k", char: "—", codePoint: "U+2014" },
  ]);
});

test("enumerates every violation instead of stopping at the first", () => {
  const rows = findCp932Violations([
    ["one", "x—y·z"], // two distinct outside characters in one value
    ["two", "—"], // the same outside character under another key
  ]);
  assert.deepEqual(rows, [
    { key: "one", char: "—", codePoint: "U+2014" },
    { key: "one", char: "·", codePoint: "U+00B7" },
    { key: "two", char: "—", codePoint: "U+2014" },
  ]);
});

test("collapses repeats of the same character within one value", () => {
  // The report is per unique (key, code point): a repeated offender must not
  // flood the failure output, but every distinct offender still shows.
  const rows = findCp932Violations([["k", "· · · ✓✓"]]);
  assert.deepEqual(rows, [
    { key: "k", char: "·", codePoint: "U+00B7" },
    { key: "k", char: "✓", codePoint: "U+2713" },
  ]);
});

test("passes CP932-safe copy through clean", () => {
  // Kanji, kana, the sanctioned symbols (× ― ～ ・ ￥ ○), ellipsis, brackets,
  // circled numerals, halfwidth katakana with voiced marks, ASCII.
  const text =
    "設定 × 利用実績 診断レンズ――常時ロード (Always-on) 1～2 回・800 トークン以上 ￥1,000 「健康診断」 ①ｷﾞｬﾗｰﾞ path-conditional";
  assert.deepEqual(findCp932Violations([["k", text]]), []);
});

test("halfwidth katakana bounds: U+FF61-U+FF9F inside, neighbours outside", () => {
  assert.deepEqual(findCp932Violations([["in", "｡ﾞﾟｱ"]]), []);
  assert.deepEqual(findCp932Violations([["low", "\uFF60"]]), [
    { key: "low", char: "\uFF60", codePoint: "U+FF60" },
  ]);
  assert.deepEqual(findCp932Violations([["high", "\uFFA0"]]), [
    { key: "high", char: "\uFFA0", codePoint: "U+FFA0" },
  ]);
});

test("representative symbols: sanctioned marks pass, lookalikes fail", () => {
  assert.deepEqual(findCp932Violations([["ok", "¥‾×―～・￥○●…"]]), []);
  const rows = findCp932Violations([["ng", "—·✓•"]]);
  assert.deepEqual(
    rows.map((r) => r.codePoint),
    ["U+2014", "U+00B7", "U+2713", "U+2022"],
  );
});

test("an astral character is one code point, not two lone surrogates", () => {
  // 𩸽 (U+29E3D, JIS X 0213 only) must surface once, as U+29E3D.
  assert.deepEqual(findCp932Violations([["k", "𩸽"]]), [
    { key: "k", char: "𩸽", codePoint: "U+29E3D" },
  ]);
});

test("the generated range table is sorted and non-overlapping", () => {
  // A regeneration bug would corrupt the binary search's precondition.
  assert.ok(CP932_RANGES.length > 0, "table must not be empty");
  for (let i = 1; i < CP932_RANGES.length; i++) {
    assert.ok(
      CP932_RANGES[i - 1][1] < CP932_RANGES[i][0],
      `range ${i - 1} (${CP932_RANGES[i - 1]}) overlaps range ${i} (${CP932_RANGES[i]})`,
    );
  }
});

test("the real ja dictionary is CP932-clean", async () => {
  // The gate's integration half (BDD: current dictionary stays green). en
  // values are deliberately out of scope (BDD scenario 3).
  const i18nUrl = new URL("../../src/web/assets/i18n.js", import.meta.url);
  const { DICTIONARIES, GLOSSARY } = await import(i18nUrl);
  const entries = Object.entries(DICTIONARIES.ja);
  for (const [entryKey, entry] of Object.entries(GLOSSARY)) {
    entries.push([`GLOSSARY.${entryKey}.term.ja`, entry.term.ja]);
    entries.push([`GLOSSARY.${entryKey}.body.ja`, entry.body.ja]);
  }
  const rows = findCp932Violations(entries);
  assert.deepEqual(
    rows,
    [],
    `ja values contain non-CP932 characters: ${rows.map((r) => `${r.key} ${r.char} ${r.codePoint}`).join(", ")}`,
  );
});
