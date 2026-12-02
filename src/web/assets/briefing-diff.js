/**
 * Pure briefing-edit analysis helpers for the optimize screen (Slice 4's
 * briefing edit, PBI 2026-12-03-01): the row-diff summary an applied draft
 * shows against its generated base, and the all-headings-lost check that
 * drives the skeleton warning. No imports, no DOM, no state — pure functions
 * over strings, so plain Node imports this file directly for unit tests
 * (`e2e/scripts/briefing-diff.test.mjs`), the same way it imports i18n.js.
 */

/** Line cap past which the diff summary stops matching lines and only counts. */
export const BRIEFING_DIFF_MAX_LINES = 1000;

/**
 * Row-diff summary of an edited briefing against its generated base: one
 * pass per side counts which edited lines the base still has (a multiset,
 * not an alignment). Linear throughout ― no nested comparison a huge pasted
 * text could push into O(n^2) ― and past the line cap it degrades to plain
 * line-count arithmetic, so the summary always answers. Pure: mutates
 * nothing, `max` injectable for tests.
 */
export function summarizeLineDiff(baseText, editText, { max = BRIEFING_DIFF_MAX_LINES } = {}) {
  const base = String(baseText ?? "").split("\n");
  const edit = String(editText ?? "").split("\n");
  if (base.length > max || edit.length > max) {
    return {
      added: Math.max(0, edit.length - base.length),
      removed: Math.max(0, base.length - edit.length),
      capped: true,
    };
  }
  const counts = new Map();
  for (const line of base) counts.set(line, (counts.get(line) || 0) + 1);
  let kept = 0;
  for (const line of edit) {
    const have = counts.get(line) || 0;
    if (have > 0) {
      counts.set(line, have - 1);
      kept += 1;
    }
  }
  return { added: edit.length - kept, removed: base.length - kept, capped: false };
}

/**
 * Whether the edit keeps none of the generated briefing's `##` headings (the
 * sections the advisor plan is organized by). Trimmed whole-line match; a
 * generated text without headings never warns, since there is nothing to
 * lose. Pure.
 */
export function lostAllBriefingHeadings(baseText, editText) {
  const base = String(baseText ?? "")
    .split("\n")
    .map((line) => line.trim())
    .filter((line) => line.startsWith("## "));
  if (base.length === 0) return false;
  const kept = new Set(
    String(editText ?? "")
      .split("\n")
      .map((line) => line.trim()),
  );
  return !base.some((heading) => kept.has(heading));
}
