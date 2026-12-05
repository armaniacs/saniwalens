// Deliberately violating fixture for cp932-gui.test.mjs (Tauri GUI Slice 1,
// 2026-12-04). A gui/dist app.js-shaped source: ja display copy in
// double-quoted literals, one of them carrying U+2014, the house charset
// rule's canonical outside character (U+2015 is the sanctioned stand-in).
// Read as source text by the test only; never imported by the app.
const STAGE_LABELS = {
  done: "解析が完了しました",
  failed: "解析が失敗—しました",
};
export default STAGE_LABELS;
