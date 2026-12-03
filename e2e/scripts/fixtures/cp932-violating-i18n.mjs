// Deliberately CP932-violating i18n fixture (PBI 2026-12-03-06): the same
// export shape as src/web/assets/i18n.js in miniature, with one U+2014 (em
// dash) planted in a module-level ja label-map value. cp932-fixture.test.mjs
// replays the gate's failure path against it and asserts the failure names
// the key and the character; nothing else imports this file. Comments here
// use U+2015 (―) per house style: the violation lives only in the string
// data, which is the point of the fixture.
export const DICTIONARIES = {
  en: { "fixture.copy": "fixture copy" },
  ja: { "fixture.copy": "フィクスチャ文言" },
};

export const GLOSSARY = {
  "fixture-entry": {
    term: { en: "fixture term", ja: "フィクスチャ用語" },
    body: { en: "fixture body", ja: "フィクスチャ本文" },
  },
};

export const MISSING_LABEL_COPY = {
  en: "(missing label)",
  ja: "(表示ラベル未定義)",
};

export const ELAPSED_COPY = {
  just_now: { en: "just now", ja: "たった今" },
};

export const WEDGE_LABELS_JA = {
  "UNUSED": "未使用",
  "ALWAYS-ON HEAVY": "常時ロード—肥大", // the planted U+2014 violation
};

export const LOAD_MODE_LABELS = {
  startup_full: { en: "Always-on", ja: "常時ロード" },
};

export const SURFACE_KIND_LABELS = {
  skill: { en: "skill", ja: "スキル" },
};

export const FRICTION_SUGGESTIONS = {
  en: { "edit-precondition": "re-read before editing" },
  ja: { "edit-precondition": "編集前の再読み込みを徹底" },
};
