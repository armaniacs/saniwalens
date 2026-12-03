// Unit tests for the CP932 encodability gate (PBI 2026-12-03-03): the pure
// checker that web-check runs over every ja i18n value. Node's TextEncoder is
// UTF-8-only and TextDecoder('shift_jis') only decodes, so the checker works
// from a generated range table (cp932-generate.mjs, sourced from the WHATWG
// index-jis0208.txt). These tests pin both directions ― every violation is
// reported with its key and code point, allowed copy (kanji, kana, halfwidth
// kana, CP932 symbols) passes ― plus the table's integrity and the real
// dictionary's cleanliness (same import-the-real-asset pattern as
// i18n-parity.test.mjs). PBI 2026-12-03-06 widens the walk: non-string walk
// targets signal instead of passing silently, and `jaDisplayEntries`
// enumerates every ja source in i18n.js (the module-level label maps
// included), so the real-dictionary test below covers all of them.
import test from "node:test";
import assert from "node:assert/strict";

import {
  CP932_RANGES,
  findCp932Violations,
  formatCp932Row,
  jaDisplayEntries,
} from "./cp932-check.mjs";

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

test("a non-string walk target becomes a signal row instead of a silent skip", () => {
  // PBI 2026-12-03-06 scenario 3: a walk source that stops being copy
  // (nesting drift, a renamed export) must surface as a coverage escape,
  // not pass silently. The row carries the value's type; the gate's
  // assertion then fails naming the key.
  const rows = findCp932Violations([
    ["clean", "設定"],
    ["nested", { ja: "—" }],
    ["nil", null],
    ["num", 42],
  ]);
  assert.deepEqual(rows, [
    { key: "nested", nonString: "object" },
    { key: "nil", nonString: "null" },
    { key: "num", nonString: "number" },
  ]);
});

test("non-string signals collapse repeats per key like violations do", () => {
  const rows = findCp932Violations([
    ["k", { once: 1 }],
    ["k", { twice: 2 }],
  ]);
  assert.deepEqual(rows, [{ key: "k", nonString: "object" }]);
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

test("jaDisplayEntries enumerates every ja source with dotted keys", () => {
  // A same-shape miniature of src/web/assets/i18n.js: the gate's walk list
  // covers the dictionary, the glossary's ja term/body, and the module-level
  // ja copy maps the display helpers draw from (PBI 2026-12-03-06).
  const entries = jaDisplayEntries({
    DICTIONARIES: {
      en: { "a.en": "en copy" },
      ja: { "a.ja": "テスト", "b.ja": "—" },
    },
    GLOSSARY: {
      term1: { term: { en: "t", ja: "用語" }, body: { en: "b", ja: "本文" } },
    },
    MISSING_LABEL_COPY: { en: "(missing label)", ja: "(表示ラベル未定義)" },
    ELAPSED_COPY: { just_now: { en: "just now", ja: "たった今" } },
    WEDGE_LABELS_JA: { "UNUSED": "未使用" },
    LOAD_MODE_LABELS: { startup_full: { en: "Always-on", ja: "常時ロード" } },
    SURFACE_KIND_LABELS: { skill: { en: "skill", ja: "スキル" } },
    FRICTION_SUGGESTIONS: {
      en: { "edit-precondition": "re-read before editing" },
      ja: { "edit-precondition": "編集前の再読み込みを徹底" },
    },
  });
  assert.deepEqual(entries, [
    ["DICTIONARIES.ja.a.ja", "テスト"],
    ["DICTIONARIES.ja.b.ja", "—"],
    ["GLOSSARY.term1.term.ja", "用語"],
    ["GLOSSARY.term1.body.ja", "本文"],
    ["MISSING_LABEL_COPY.ja", "(表示ラベル未定義)"],
    ["ELAPSED_COPY.just_now.ja", "たった今"],
    ["WEDGE_LABELS_JA.UNUSED", "未使用"],
    ["LOAD_MODE_LABELS.startup_full.ja", "常時ロード"],
    ["SURFACE_KIND_LABELS.skill.ja", "スキル"],
    ["FRICTION_SUGGESTIONS.ja.edit-precondition", "編集前の再読み込みを徹底"],
  ]);
});

test("jaDisplayEntries keeps en out of the gate", () => {
  // PBI 2026-12-03-03 scenario 3: en copy stays out of scope, so the
  // `{en, ja}`-shaped sources contribute their ja side only.
  const entries = jaDisplayEntries({
    DICTIONARIES: { en: { "a.en": "en copy" }, ja: { "a.ja": "ja copy" } },
    GLOSSARY: { e: { term: { en: "en term", ja: "ja term" }, body: { en: "en body", ja: "ja body" } } },
    MISSING_LABEL_COPY: { en: "(missing label)", ja: "(表示ラベル未定義)" },
    ELAPSED_COPY: { just_now: { en: "just now", ja: "たった今" } },
    WEDGE_LABELS_JA: { "UNUSED": "未使用" },
    LOAD_MODE_LABELS: { startup_full: { en: "Always-on", ja: "常時ロード" } },
    SURFACE_KIND_LABELS: { skill: { en: "skill", ja: "スキル" } },
    FRICTION_SUGGESTIONS: { en: { k: "en" }, ja: { k: "ja" } },
  });
  const enKeys = entries.filter(([key]) => key.includes(".en")).map(([key]) => key);
  assert.deepEqual(enKeys, []);
  const enValues = entries.filter(([, value]) => value === "en copy" || value === "en term" || value === "just now");
  assert.deepEqual(enValues, []);
});

test("jaDisplayEntries signals a vanished source instead of walking nothing", () => {
  // A renamed or deleted ja source must surface as a non-string signal row
  // (which fails the real-dictionary test below), not quietly shrink the
  // gate's coverage (PBI 2026-12-03-06).
  const entries = jaDisplayEntries({});
  assert.deepEqual(entries.map(([key]) => key), [
    "DICTIONARIES",
    "GLOSSARY",
    "MISSING_LABEL_COPY",
    "ELAPSED_COPY",
    "WEDGE_LABELS_JA",
    "LOAD_MODE_LABELS",
    "SURFACE_KIND_LABELS",
    "FRICTION_SUGGESTIONS",
  ]);
  assert.deepEqual(
    findCp932Violations(entries).map((row) => row.nonString),
    Array(8).fill("undefined"),
  );
});

test("the real ja dictionary is CP932-clean", async () => {
  // The gate's integration half (BDD: current dictionary stays green). en
  // values are deliberately out of scope (BDD scenario 3). The walk is the
  // gate's own jaDisplayEntries, so this covers every ja display string in
  // i18n.js: dictionary, glossary, and the module-level ja label maps
  // (PBI 2026-12-03-06).
  const i18nUrl = new URL("../../src/web/assets/i18n.js", import.meta.url);
  const i18n = await import(i18nUrl);
  const rows = findCp932Violations(jaDisplayEntries(i18n));
  assert.deepEqual(
    rows,
    [],
    `ja values contain non-CP932 characters or non-string walk targets: ${rows.map(formatCp932Row).join(", ")}`,
  );
});

test("the real walk reaches every ja source", async () => {
  // Coverage guard for the walk list itself: if a ja source stops being
  // reached (a rename, a reshape), this names it before the gate can pass
  // while covering less (PBI 2026-12-03-06).
  const i18nUrl = new URL("../../src/web/assets/i18n.js", import.meta.url);
  const i18n = await import(i18nUrl);
  const keys = jaDisplayEntries(i18n).map(([key]) => key);
  const prefixes = [
    "DICTIONARIES.ja.",
    "GLOSSARY.",
    "MISSING_LABEL_COPY.ja",
    "ELAPSED_COPY.",
    "WEDGE_LABELS_JA.",
    "LOAD_MODE_LABELS.",
    "SURFACE_KIND_LABELS.",
    "FRICTION_SUGGESTIONS.ja.",
  ];
  const missed = prefixes.filter((prefix) => !keys.some((key) => key.startsWith(prefix)));
  assert.deepEqual(missed, [], `the gate's walk does not reach: ${missed.join(", ")}`);
});
