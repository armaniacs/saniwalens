/**
 * CSV / JSON exporters and the in-memory download helper for the SQL result
 * downloads.
 *
 * Security invariants:
 *  - CSV cells that a spreadsheet could execute as a formula are neutralized.
 *
 * (The token-free single-file HTML snapshot builder retired with PBI 14:
 * the redacted shareable bundle moved to `saniwalens export` and the native
 * GUI's save_export_bundle IPC, so the snapshot redaction policy lives in
 * `src/cli/export.rs` now.)
 */

const FORMULA_PREFIX = /^[=+\-@\t\r]/;

/** Neutralize one CSV cell and apply RFC 4180 quoting. Numbers stay numeric. */
function csvCell(value) {
  if (value === null || value === undefined) return "";
  if (typeof value === "number") return Number.isFinite(value) ? String(value) : "";
  if (typeof value === "boolean") return value ? "true" : "false";
  let text = typeof value === "string" ? value : JSON.stringify(value);
  if (FORMULA_PREFIX.test(text)) text = `'${text}`;
  if (/[",\r\n]/.test(text)) text = `"${text.replace(/"/g, '""')}"`;
  return text;
}

/** RFC 4180 CSV (CRLF rows) with formula-injection neutralization. */
export function buildCsv(columns, rows) {
  const lines = [columns.map(csvCell).join(",")];
  for (const row of rows) {
    lines.push(columns.map((_, i) => csvCell(row[i])).join(","));
  }
  return lines.join("\r\n") + "\r\n";
}

/** Rows-as-objects JSON for the SQL result download. */
export function buildJson(columns, rows) {
  const out = rows.map((row) => {
    const obj = {};
    columns.forEach((c, i) => {
      obj[c] = row[i] === undefined ? null : row[i];
    });
    return obj;
  });
  return JSON.stringify(out, null, 2) + "\n";
}

/** Trigger a browser download for in-memory text via a same-document blob. */
export function downloadText(filename, text, mime) {
  const blob = new Blob([text], { type: mime });
  const href = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = href;
  a.download = filename;
  a.rel = "noopener";
  document.body.append(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(href), 1000);
}
