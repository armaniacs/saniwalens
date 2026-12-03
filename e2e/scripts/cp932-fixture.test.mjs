// Pins the CP932 gate's failure path end-to-end (PBI 2026-12-03-06). PBI
// 2026-12-03-03's RED run proved once, against the real dictionary, that a
// ja violation fails web-check with the key and character named, but no
// permanent test replayed that failure ― the wiring was only verified
// structurally. This one imports the deliberately violating fixture (a
// module-level ja label map carrying U+2014, the exact position class the
// 2026-12-03-06 walk extension added) and asserts the same walk the
// real-dictionary test runs surfaces the violation and formats a failure
// message naming its key and character. Registered in web-check.mjs, so the
// BDD scenario "a function-local ja violation drops the gate" stays pinned
// instead of depending on a one-off manual edit.
import test from "node:test";
import assert from "node:assert/strict";

import {
  findCp932Violations,
  formatCp932Row,
  jaDisplayEntries,
} from "./cp932-check.mjs";

const fixtureUrl = new URL("./fixtures/cp932-violating-i18n.mjs", import.meta.url);
const fixture = await import(fixtureUrl);

test("a ja violation in a label map fails the gate naming key and character", () => {
  const rows = findCp932Violations(jaDisplayEntries(fixture));
  assert.deepEqual(rows, [
    { key: "WEDGE_LABELS_JA.ALWAYS-ON HEAVY", char: "—", codePoint: "U+2014" },
  ]);
  // The failure output (the same formatting the real-dictionary test uses)
  // must name the key and the offending character: the PBI's BDD scenario
  // "そのキーと文字が列挙される".
  const failureMessage = rows.map(formatCp932Row).join(", ");
  assert.ok(failureMessage.includes("WEDGE_LABELS_JA.ALWAYS-ON HEAVY"), failureMessage);
  assert.ok(failureMessage.includes("—"), failureMessage);
  assert.ok(failureMessage.includes("U+2014"), failureMessage);
});
