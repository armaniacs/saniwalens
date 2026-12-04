// Key-symmetry gate for the desktop GUI dictionaries (Tauri GUI Slice 2,
// tiny-fix g8, 2026-12-04). gui/dist/app.js cannot be imported under Node (it
// binds to window.__TAURI__ and the DOM at module scope), so like the CP932
// gate this test reads the DICTIONARIES literal out of the source text: a
// balanced-brace scan over double-quoted strings (the app.js house style)
// isolates the `en` and `ja` blocks, and `"key":` pairs name the copy keys.
// Verdict is by key-name set via keyDiff (the 2026-12-03 extraction idiom),
// never by count: equal counts with different names must fail, which the
// CP932 family floor alone cannot see.
import test from "node:test";
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";

import { keyDiff } from "./keydiff.mjs";

const appUrl = new URL("../../gui/dist/app.js", import.meta.url);

// Scan a double-quoted string starting at the opening quote, honouring
// backslash escapes; returns the index just past the closing quote.
function scanString(source, start) {
  let i = start + 1;
  while (i < source.length) {
    if (source[i] === "\\") {
      i += 2;
    } else if (source[i] === '"') {
      return i + 1;
    } else {
      i += 1;
    }
  }
  throw new Error("unterminated string literal in gui/dist/app.js scan");
}

// The index just past the `}` balancing the `{` at open: skips line/block
// comments and single-quoted/template literals the house style forbids, so a
// stray brace in a comment cannot unbalance the scan.
function balancedEnd(source, open) {
  let i = open + 1;
  let depth = 1;
  while (i < source.length && depth > 0) {
    const ch = source[i];
    const next = source[i + 1];
    if (ch === "\n") {
      i += 1;
    } else if (ch === "/" && next === "/") {
      while (i < source.length && source[i] !== "\n") i += 1;
    } else if (ch === "/" && next === "*") {
      i += 2;
      while (i < source.length && !(source[i] === "*" && source[i + 1] === "/")) i += 1;
      i += 2;
    } else if (ch === '"') {
      i = scanString(source, i);
    } else if (ch === "'" || ch === "`") {
      i = scanString(source, i);
    } else {
      if (ch === "{") depth += 1;
      if (ch === "}") depth -= 1;
      i += 1;
    }
  }
  if (depth !== 0) throw new Error("unbalanced braces in gui/dist/app.js scan");
  return i;
}

// The object literal following `label: {` at the first occurrence of label
// after `from`, as source text.
function blockAfter(source, label, from) {
  const at = source.indexOf(label, from);
  assert.ok(at !== -1, `gui/dist/app.js lacks dictionary block ${label}`);
  const open = source.indexOf("{", at);
  assert.ok(open !== -1, `gui/dist/app.js block ${label} has no opening brace`);
  return source.slice(open, balancedEnd(source, open));
}

// Every `"dotted.key":` name in one dictionary block.
function blockKeys(block) {
  const keys = new Set();
  const pattern = /"((?:[^"\\]|\\.)*)"\s*:/g;
  let match;
  while ((match = pattern.exec(block)) !== null) {
    keys.add(JSON.parse(`"${match[1]}"`));
  }
  return keys;
}

function dictionaryKeys(source) {
  const dictionariesAt = source.indexOf("const DICTIONARIES");
  assert.ok(dictionariesAt !== -1, "gui/dist/app.js lacks const DICTIONARIES");
  const en = blockKeys(blockAfter(source, "en:", dictionariesAt));
  const ja = blockKeys(blockAfter(source, "ja:", dictionariesAt));
  return { en, ja };
}

test("gui DICTIONARIES en and ja hold the same key names", async () => {
  const source = await readFile(appUrl, "utf8");
  const { en, ja } = dictionaryKeys(source);
  // Extraction honesty: known copy keys must be found, so a scanner that
  // extracts nothing fails here rather than passing vacuously.
  for (const key of ["tabs.doctor", "rail.analyze", "head.durationSec"]) {
    assert.ok(en.has(key), `en dictionary key not extracted: ${key}`);
    assert.ok(ja.has(key), `ja dictionary key not extracted: ${key}`);
  }
  const diff = keyDiff(
    Object.fromEntries([...en].map((key) => [key, true])),
    Object.fromEntries([...ja].map((key) => [key, true])),
  );
  const summary = `only in en: [${diff.onlyInEn.join(", ")}] / only in ja: [${diff.onlyInJa.join(", ")}]`;
  assert.deepEqual(diff, { onlyInEn: [], onlyInJa: [] }, `gui i18n key parity broken — ${summary}`);
});
