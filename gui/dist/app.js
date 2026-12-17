// saniwalens desktop GUI frontend (Tauri Slice 1) — zero-build ES module.
// Talks to the backend through Tauri v2's global bridge (`withGlobalTauri`),
// renders the same typed payloads the web API serves, and keeps every
// backend-derived string out of innerHTML (textContent only).
// Contract: docs/specs/gui.md "Frontend Contract (gui/dist/)".
//
// Style note: every string in this file is double-quoted. The CP932 gate
// extracts ja copy from this source text (guiSourceEntries in
// e2e/scripts/cp932-check.mjs, the boot.js tiny-fix t1 precedent), and that
// extraction reads double-quoted literals only.

const bridge = window.__TAURI__;
const invoke = bridge && bridge.core ? bridge.core.invoke : undefined;
const listen = bridge && bridge.event ? bridge.event.listen : undefined;

const PROGRESS_EVENT = "saniwalens://progress";
const VIEWS = ["doctor", "waste", "inventory", "usage", "failures", "stuck", "trend", "models", "sessions", "prompts", "sql", "config"];

// --- i18n ----------------------------------------------------------------

// en/ja keep identical key sets; the boot assert below checks that. ja copy
// stays inside CP932 (the horizontal bar is U+2015, never U+2014) and the
// gate walks every ja literal in this file.
const DICTIONARIES = {
  en: {
    "rail.harness": "Harness",
    "rail.window": "Window",
    "window.lastPlaceholder": "e.g. 7d",
    "window.sincePlaceholder": "e.g. 2026-01-01",
    "window.untilPlaceholder": "e.g. 2026-12-31",
    "rail.scope": "Scope",
    "scope.hint": "Global is machine-wide config. Project is one directory you ran in.",
    "scope.all": "All (global + projects)",
    "scope.global": "Global only",
    "scope.projects": "All projects",
    "scope.noProjects": "No projects yet (run Analyze first)",
    "rail.language": "Language",
    "rail.analyze": "Analyze",
    "rail.analyzing": "Analyzing...",
    "rail.store": "Store",
    "rail.root": "Transcript root",
    "root.choose": "Choose folder...",
    "root.reset": "Clear override",
    "root.dropHint": "Or drop a folder here",
    "root.default": "Default",
    "root.rerun": "Root changed. Run Analyze to apply it.",
    "root.error.empty": "The root path is empty.",
    "root.error.missing": "Folder not found: {path}",
    "root.error.notDir": "Not a folder: {path}",
    "rail.reveal": "Reveal",
    "rail.analyzedAt": "Analyzed at",
    "rail.sessions": "Sessions",
    "rail.projects": "Projects",
    "progress.title": "Progress",
    "progress.elapsed": "{count}s elapsed",
    "progress.busy": "Analyze is already running.",
    "progress.summary": "Analyzed {sessions} sessions ({skipped} skipped, {spans} source spans).",
    "progress.done": "Done",
    "progress.failed": "Failed",
    "stage.prepare": "Preparing...",
    "stage.read": "Reading transcripts...",
    "stage.surfaces": "Cataloguing surfaces...",
    "stage.store": "Writing store...",
    "stage.advisor": "Running advisor...",
    "tabs.doctor": "Doctor",
    "tabs.waste": "Waste",
    "tabs.inventory": "Inventory",
    "tabs.usage": "Usage",
    "tabs.failures": "Failures",
    "tabs.stuck": "Stuck",
    "tabs.trend": "Trend",
    "tabs.models": "Models",
    "tabs.sessions": "Sessions",
    "tabs.prompts": "Prompts",
    "tabs.sql": "SQL",
    "tabs.config": "Config",
    "config.title": "Configuration (config.toml)",
    "config.description": "Edit the default harness, display language, and named profiles. Saving preserves comments and unknown keys. Profiles can be added or updated here; removing one still needs a file edit.",
    "config.defaultHarness": "Default harness",
    "config.language": "Language",
    "config.profiles": "Profiles",
    "config.noProfiles": "No profiles yet.",
    "config.profileName": "Profile name",
    "config.profileHarness": "Harness",
    "config.profileAdd": "Add / update profile",
    "config.invalidName": "Profile names allow letters, digits, - and _ only",
    "config.save": "Save settings",
    "config.saving": "Saving...",
    "config.saved": "Saved to {path}",
    "config.saveFailed": "Could not save settings",
    "config.path": "File: {path}",
    "config.pathMissing": "No config file location",
    "config.error.invalidHarness": "Unknown harness. Use claude, opencode, or kilocode.",
    "config.error.invalidLanguage": "Unknown language. Use en or ja.",
    "config.error.invalidProfile": "Check the profile name and harness.",
    "config.error.frozen": "Frozen mode: config editing is disabled.",
    "sql.headType": "Type",
    "sql.headName": "Name",
    "sql.queryLabel": "SQL query",
    "sql.run": "Run query",
    "sql.schemaTitle": "Schema",
    "sql.schemaHint": "SELECT sql FROM sqlite_master shows the schema",
    "sql.emptyQuery": "Enter a SQL query first",
    "sql.rowCount": "{count} rows",
    "sql.truncated": "Showing first {limit} rows",
    "sql.error.writeRefused": "Refusing: SQL writes are not allowed",
    "sql.error.timeout": "The query took too long and was stopped",
    "empty.noStore.title": "No store yet",
    "empty.noStore.hint": "Run Analyze to build the store from this harness's transcripts; the views then read it. Nothing is written until you run it.",
    "empty.noData.title": "Nothing in this window",
    "empty.noData.hint": "No sessions match the current window and scope. Widen the window, clear the scope, or run Analyze again.",
    "error.title": "Something went wrong",
    "error.noBridge": "Tauri bridge not found. Open the window bundled with saniwalens-gui.",
    "error.unknown": "Unknown error",
    "section.global": "Global",
    "section.projects": "Projects",
    "section.agents": "By agent",
    "section.friction": "Friction categories",
    "section.surfaces": "Surfaces to look at",
    "section.skills": "By skill",
    "section.kinds": "By kind",
    "section.totals": "Totals",
    "section.behaviors": "Behaviors",
    "section.candidates": "Candidates",
    "section.chart": "Chart",
    "section.modelsMain": "Main thread",
    "section.modelsSub": "Subagents",
    "card.mainOut": "Main output",
    "card.subTokens": "Subagent tokens",
    "card.subAgents": "Subagent runs",
    "card.configTokens": "Config tokens",
    "card.floor": "Floor",
    "card.cdPct": "Cd share",
    "card.steerPct": "Steer share",
    "card.correctPct": "Correct share",
    "card.wedges": "Wedges",
    "card.unknownModes": "Unknown load modes",
    "card.unresolvedRules": "Unresolved rules",
    "card.surfaces": "Surfaces",
    "card.staticTotal": "Static tokens (known)",
    "card.startupTotal": "Startup tokens (known)",
    "card.coverage": "Agent split coverage",
    "card.total": "Total",
    "card.pruned": "Pruned",
    "card.episodes": "Episodes",
    "card.unknownLabels": "Unknown labels",
    "coverage.line": "Known {knownTokens} / {totalTokens} tokens, {knownRuns} / {totalRuns} runs.",
    "savings.tokens": "Tokens",
    "savings.unknown_schema": "Unknown schema",
    "savings.declutter": "Declutter",
    "findings.unused": "Unused",
    "findings.alwaysOnHeavy": "Always-on heavy",
    "agent.unknown": "(unknown)",
    "note.unknownModes": "Unknown load modes: {labels}",
    "note.unresolvedRules": "Unresolved rules: {labels}",
    "note.unknownLabels": "Unknown labels: {labels}",
    "note.trendWindows": "Current: {currentSince} to {currentUntil}; previous: {previousSince} to {previousUntil}",
    "head.agent": "Agent",
    "head.runs": "Runs",
    "head.outTokens": "Output tokens",
    "head.friction": "Friction category",
    "head.count": "Count",
    "head.projects": "Projects",
    "head.thrash": "Thrash files",
    "head.project": "Project",
    "head.root": "Root",
    "head.unused": "Unused",
    "head.alwaysOnHeavy": "Always-on heavy",
    "head.wedge": "Wedge",
    "head.kind": "Kind",
    "head.surface": "Surface",
    "head.finding": "Finding",
    "head.scope": "Scope",
    "head.savings": "Saving",
    "head.savingsTokens": "Startup tokens",
    "head.uses": "Uses",
    "head.suggestion": "Suggestion",
    "head.staticTokens": "Static tokens",
    "head.startupTokens": "Startup tokens",
    "head.onDemandTokens": "On-demand tokens",
    "head.loadMode": "Load mode",
    "head.status": "Status",
    "head.skill": "Skill",
    "head.invocations": "Invocations",
    "head.ctxGrowth": "Ctx growth",
    "head.durationSec": "Duration (s)",
    "head.category": "Category",
    "head.spread": "Spread",
    "head.session": "Session",
    "head.file": "File",
    "head.path": "Path",
    "head.edits": "Edits",
    "head.span": "Span",
    "head.metric": "Metric",
    "head.previous": "Previous",
    "head.current": "Current",
    "head.delta": "Delta",
    "head.direction": "Direction",
    "head.reason": "Reason",
    "head.model": "Model",
    "head.events": "Events",
    "head.slug": "Slug",
    "head.started": "Started",
    "head.behavior": "Behavior",
    "head.share": "Share",
    "head.candidate": "Candidate",
    "head.example": "Example",
    "head.from": "From",
    "optimize.open": "Optimize...",
    "optimize.title": "Optimize",
    "optimize.directives": "Directives (one per line)",
    "optimize.directivesPlaceholder": "e.g. keep skills enabled",
    "optimize.timeout": "Advisor timeout",
    "optimize.timeoutPlaceholder": "e.g. 15m (empty: default 15 min)",
    "optimize.plan": "Run plan",
    "optimize.planning": "Planning...",
    "optimize.back": "Back to views",
    "optimize.briefing": "Briefing",
    "optimize.previewApplicable": "Applicable changes",
    "optimize.previewProposal": "Proposal only (not applied)",
    "optimize.emptyPlan": "Run a plan to preview applicable changes and proposals here.",
    "optimize.planPath": "Plan",
    "optimize.none": "None",
    "optimize.previewHow": "Check the changes you want to apply, then press Apply selected. A confirmation dialog lists the target files first; originals are backed up per generation and can be restored from Cleanup.",
    "optimize.previewApplicableNote": "Exact rewrites whose current-file hash still matches. Open Show changes under each item to read the diff before selecting it.",
    "optimize.previewProposalNote": "Not applied automatically. Review by hand; the line number points into the saved plan file.",
    "optimize.noChanges": "No changes were proposed: the advisor reviewed the data and concluded nothing needs editing. The reasoning is saved in the plan file named above.",
    "optimize.diffShow": "Show changes",
    "optimize.diffSummary": "adds {added} lines, removes {removed} lines",
    "optimize.diffTruncated": "... and {count} more lines",
    "optimize.notice.busy": "An optimize run is already running.",
    "optimize.notice.headless": "The {harness} session is interactive and cannot run headless plans here. Use opencode, or run the CLI instead.",
    "optimize.notice.noAdvisor": "The {harness} command was not found, even in the usual install spots. Run the copied command in your terminal instead.",
    "optimize.notice.emptyPlan": "The {harness} advisor finished but produced no readable text, so no plan was written. Try again, or run the copied command in your terminal to watch it work.",
    "optimize.stagePlan": "Running optimize plan...",
    "optimize.stageApply": "Applying optimize plan...",
    "optimize.stageRollback": "Restoring backup...",
    "optimize.apply": "Apply selected",
    "optimize.applying": "Applying...",
    "optimize.selected": "{count} selected",
    "optimize.result": "Result",
    "optimize.applied": "Applied",
    "optimize.generation": "Generation",
    "optimize.generationPending": "Determined when applied",
    "optimize.dialog.title": "Confirm apply",
    "optimize.dialog.lead": "Apply {count} file(s)? Backups are kept per generation.",
    "optimize.dialog.wouldApply": "Files to apply",
    "optimize.dialog.backups": "Backups stay next to the saved plans, one directory per generation, never overwritten.",
    "optimize.dialog.confirm": "Apply",
    "optimize.dialog.cancel": "Cancel (keep plan)",
    "optimize.dialog.kept": "Cancelled. The plan is kept and nothing was changed.",
    "optimize.notice.frozen": "Frozen mode: applying is disabled.",
    "optimize.notice.copied": "CLI command copied.",
    "optimize.copyCli": "Copy CLI command",
    "cleanup.open": "Cleanup...",
    "cleanup.title": "Cleanup",
    "cleanup.plans": "Plans",
    "cleanup.backups": "Backups",
    "cleanup.empty": "Nothing saved yet.",
    "cleanup.keep": "Keep newest per area",
    "cleanup.refresh": "Refresh list",
    "cleanup.sweep": "Delete older",
    "cleanup.sweeping": "Deleting...",
    "cleanup.restore": "Restore",
    "cleanup.notice.busy": "A cleanup or optimize run is already running.",
    "cleanup.notice.keep": "Keep must be a non-negative integer.",
    "cleanup.result": "Result",
    "cleanup.removed": "Removed",
    "cleanup.kept": "Kept",
    "cleanup.skipped": "Skipped",
    "cleanup.dialog.title": "Confirm restore",
    "cleanup.dialog.lead": "Restore {count} file(s) from this backup generation?",
    "cleanup.dialog.wouldRestore": "Files to restore",
    "cleanup.dialog.external": "Also restore files changed since the apply",
    "cleanup.dialog.confirm": "Restore",
    "cleanup.dialog.cancel": "Cancel",
    "cleanup.dialog.kept": "Cancelled. The generation is kept and nothing was changed.",
    "cleanup.restored": "Restored {count} file(s) from {generation}",
    "export.open": "Export...",
    "export.saved": "Saved bundle to {path}",
    "export.saveFailed": "Could not save bundle",
    "export.noStore": "Nothing to export yet. Run Analyze first.",
    "head.size": "Size",
    "head.modified": "Modified",
    "inventory.clear": "Clear filters",
    "inventory.shown": "Showing {shown} / {total}",
    "inventory.noMatch": "No items match the filters.",
    "inventory.filterLabel": "Filter",
    "inventory.filterTextPlaceholder": "contains",
    "inventory.filterNumberPlaceholder": ">=100",
    "inventory.sortHint": "Click to sort",
  },
  ja: {
    "rail.harness": "ハーネス",
    "rail.window": "期間",
    "window.lastPlaceholder": "例: 7d",
    "window.sincePlaceholder": "例: 2026-01-01",
    "window.untilPlaceholder": "例: 2026-12-31",
    "rail.scope": "スコープ",
    "scope.hint": "GlobalはPC全体の設定。Projectは作業した1つのフォルダです。",
    "scope.all": "全体（Global + 全プロジェクト）",
    "scope.global": "Globalのみ",
    "scope.projects": "全プロジェクト",
    "scope.noProjects": "プロジェクトはまだありません(先に解析してください)",
    "rail.language": "言語",
    "rail.analyze": "解析",
    "rail.analyzing": "解析中...",
    "rail.store": "ストア",
    "rail.root": "transcript の場所",
    "root.choose": "フォルダを指定する",
    "root.reset": "指定を消す",
    "root.dropHint": "フォルダをここにドロップ",
    "root.default": "既定",
    "root.rerun": "場所を変えました。解析を実行してください。",
    "root.error.empty": "場所が空です。",
    "root.error.missing": "フォルダがありません: {path}",
    "root.error.notDir": "フォルダではありません: {path}",
    "rail.reveal": "保存場所を表示",
    "rail.analyzedAt": "解析日時",
    "rail.sessions": "セッション",
    "rail.projects": "プロジェクト",
    "progress.title": "進捗",
    "progress.elapsed": "経過 {count} 秒",
    "progress.busy": "解析がすでに実行中です。",
    "progress.summary": "セッション {sessions} 件を解析しました（スキップ {skipped} 件、入力スパン {spans} 件）。",
    "progress.done": "完了",
    "progress.failed": "失敗",
    "stage.prepare": "準備中...",
    "stage.read": "読み込み中...",
    "stage.surfaces": "設定を目録化中...",
    "stage.store": "ストアに書き込み中...",
    "stage.advisor": "アドバイザー実行中...",
    "tabs.doctor": "診断",
    "tabs.waste": "ムダ",
    "tabs.inventory": "目録",
    "tabs.usage": "利用実績",
    "tabs.failures": "失敗",
    "tabs.stuck": "停滞",
    "tabs.trend": "推移",
    "tabs.models": "モデル",
    "tabs.sessions": "セッション",
    "tabs.prompts": "プロンプト",
    "tabs.sql": "SQL",
    "tabs.config": "設定",
    "config.title": "設定 (config.toml)",
    "config.description": "既定のハーネス・表示言語・名前付きプロファイルを編集します。保存してもコメントや未知のキーは保持されます。プロファイルの削除はファイルの直接編集で行ってください。",
    "config.defaultHarness": "既定のハーネス",
    "config.language": "表示言語",
    "config.profiles": "プロファイル",
    "config.noProfiles": "プロファイルはまだありません。",
    "config.profileName": "プロファイル名",
    "config.profileHarness": "ハーネス",
    "config.profileAdd": "プロファイルを追加・更新",
    "config.invalidName": "プロファイル名は英数・-・_ のみです",
    "config.save": "設定を保存",
    "config.saving": "保存中...",
    "config.saved": "{path} に保存しました",
    "config.saveFailed": "設定の保存に失敗しました",
    "config.path": "ファイル: {path}",
    "config.pathMissing": "設定ファイルの場所がありません",
    "config.error.invalidHarness": "不明なハーネスです。claude・opencode・kilocode のいずれかにしてください。",
    "config.error.invalidLanguage": "不明な言語です。en か ja にしてください。",
    "config.error.invalidProfile": "プロファイル名とハーネスを確認してください。",
    "config.error.frozen": "凍結モード中のため設定を編集できません。",
    "sql.headType": "種別",
    "sql.headName": "名前",
    "sql.queryLabel": "SQLクエリ",
    "sql.run": "実行",
    "sql.schemaTitle": "スキーマ",
    "sql.schemaHint": "SELECT sql FROM sqlite_master でスキーマを確認できます",
    "sql.emptyQuery": "SQLクエリを入力してください",
    "sql.rowCount": "{count}件",
    "sql.truncated": "先頭{limit}件を表示",
    "sql.error.writeRefused": "拒否: SQLの書き込みはできません",
    "sql.error.timeout": "クエリが時間切れで停止しました",
    "empty.noStore.title": "ストアがまだありません",
    "empty.noStore.hint": "「解析」を実行すると、このハーネスのトランスクリプトからストアが作られ、各ビューはその結果を読みます。実行するまで書き込みは行われません。",
    "empty.noData.title": "この期間のデータはありません",
    "empty.noData.hint": "現在の期間とスコープに一致するセッションがありません。期間を広げる、スコープを空にする、解析をやり直す、のいずれかを試してください。",
    "error.title": "問題が発生しました",
    "error.noBridge": "Tauri ブリッジが見つかりません。saniwalens-gui 同梱のウィンドウから開いてください。",
    "error.unknown": "不明なエラー",
    "section.global": "全体",
    "section.projects": "プロジェクト",
    "section.agents": "エージェント別",
    "section.friction": "摩擦カテゴリ",
    "section.surfaces": "着目すべき設定面",
    "section.skills": "スキル別",
    "section.kinds": "種別ごと",
    "section.totals": "合計",
    "section.behaviors": "振る舞い",
    "section.candidates": "候補",
    "section.chart": "グラフ",
    "section.modelsMain": "メインスレッド",
    "section.modelsSub": "サブエージェント",
    "card.mainOut": "メイン出力",
    "card.subTokens": "サブエージェント トークン",
    "card.subAgents": "サブエージェント実行",
    "card.configTokens": "設定トークン",
    "card.floor": "フロア",
    "card.cdPct": "cd 比率",
    "card.steerPct": "ステア比率",
    "card.correctPct": "訂正比率",
    "card.wedges": "ウェッジ",
    "card.unknownModes": "不明なロードモード",
    "card.unresolvedRules": "未解決ルール",
    "card.surfaces": "設定面",
    "card.staticTotal": "静的トークン（既知）",
    "card.startupTotal": "起動トークン（既知）",
    "card.coverage": "エージェント分割カバー率",
    "card.total": "合計",
    "card.pruned": "除外件数",
    "card.episodes": "停滞件数",
    "card.unknownLabels": "不明ラベル",
    "coverage.line": "既知 {knownTokens} / {totalTokens} トークン、{knownRuns} / {totalRuns} 実行。",
    "savings.tokens": "トークン",
    "savings.unknown_schema": "未解決スキーマ",
    "savings.declutter": "整理",
    "findings.unused": "未使用",
    "findings.alwaysOnHeavy": "常時ロード肥大",
    "agent.unknown": "（不明）",
    "note.unknownModes": "不明なロードモード: {labels}",
    "note.unresolvedRules": "未解決ルール: {labels}",
    "note.unknownLabels": "不明ラベル: {labels}",
    "note.trendWindows": "今回: {currentSince} から {currentUntil}、前回: {previousSince} から {previousUntil}",
    "head.agent": "エージェント",
    "head.runs": "実行",
    "head.outTokens": "出力トークン",
    "head.friction": "摩擦カテゴリ",
    "head.count": "件数",
    "head.projects": "プロジェクト数",
    "head.thrash": "連続リトライ編集",
    "head.project": "プロジェクト",
    "head.root": "ルート",
    "head.unused": "未使用",
    "head.alwaysOnHeavy": "常時ロード肥大",
    "head.wedge": "ウェッジ",
    "head.kind": "種別",
    "head.surface": "対象",
    "head.finding": "指摘",
    "head.scope": "スコープ",
    "head.savings": "削減",
    "head.savingsTokens": "起動トークン",
    "head.uses": "使用",
    "head.suggestion": "提案",
    "head.staticTokens": "静的トークン",
    "head.startupTokens": "起動トークン",
    "head.onDemandTokens": "必要時トークン",
    "head.loadMode": "ロードモード",
    "head.status": "状態",
    "head.skill": "スキル",
    "head.invocations": "呼び出し",
    "head.ctxGrowth": "文脈増加",
    "head.durationSec": "所要時間 (秒)",
    "head.category": "カテゴリ",
    "head.spread": "広がり",
    "head.session": "セッション",
    "head.file": "ファイル",
    "head.path": "パス",
    "head.edits": "編集回数",
    "head.span": "スパン",
    "head.metric": "指標",
    "head.previous": "前回",
    "head.current": "今回",
    "head.delta": "差分",
    "head.direction": "方向",
    "head.reason": "理由",
    "head.model": "モデル",
    "head.events": "イベント",
    "head.slug": "スラグ",
    "head.started": "開始",
    "head.behavior": "振る舞い",
    "head.share": "割合",
    "head.candidate": "候補",
    "head.example": "例",
    "head.from": "出典",
    "optimize.open": "最適化する",
    "optimize.title": "最適化",
    "optimize.directives": "追加指示（1行1件）",
    "optimize.directivesPlaceholder": "例: スキルは有効のままにする",
    "optimize.timeout": "アドバイザーの制限時間",
    "optimize.timeoutPlaceholder": "例: 15m（空欄で既定15分）",
    "optimize.plan": "プランを作る",
    "optimize.planning": "プラン作成中...",
    "optimize.back": "ビューに戻る",
    "optimize.briefing": "概要",
    "optimize.previewApplicable": "適用可能な変更",
    "optimize.previewProposal": "提案のみ（適用しない）",
    "optimize.emptyPlan": "プランを実行すると、適用可能な変更と提案がここに表示されます。",
    "optimize.planPath": "プラン",
    "optimize.none": "なし",
    "optimize.previewHow": "適用したい変更にチェックを入れて「選択を適用する」を押します。適用前に確認ダイアログで対象ファイルを一覧表示します。変更前の内容は世代ごとにバックアップされ、「整理する」から復元できます。",
    "optimize.previewApplicableNote": "現在のファイル内容と一致する（ハッシュが合う）正確な書き換え案です。各項目の「変更内容を見る」で差分を確認してからチェックしてください。",
    "optimize.previewProposalNote": "自動では適用できない助言です。手で確認してください。行番号は保存されたプランファイル上の位置です。",
    "optimize.noChanges": "変更の提案はありませんでした。アドバイザーがデータを確認し、書き換えは不要と判断しています。判断の理由は上に表示されたプランファイルに保存されています。",
    "optimize.diffShow": "変更内容を見る",
    "optimize.diffSummary": "追加 {added} 行・削除 {removed} 行",
    "optimize.diffTruncated": "ほか {count} 行",
    "optimize.notice.busy": "最適化の実行がすでに進行中です。",
    "optimize.notice.headless": "このハーネス（{harness}）は対話式のため、ここでプランを実行できません。opencode を使うか、CLI で実行してください。",
    "optimize.notice.noAdvisor": "{harness} コマンドが見つかりません。通常の場所も探しました。コピーしたコマンドをターミナルで実行してください。",
    "optimize.notice.emptyPlan": "{harness} は終了しましたが、読み取れる文章がなく、プランを書きませんでした。再実行するか、コピーしたコマンドをターミナルで実行して様子を見てください。",
    "optimize.stagePlan": "最適化プラン実行中...",
    "optimize.stageApply": "最適化プラン適用中...",
    "optimize.stageRollback": "バックアップを復元中...",
    "optimize.apply": "選択を適用する",
    "optimize.applying": "適用中...",
    "optimize.selected": "{count} 件を選択中",
    "optimize.result": "結果",
    "optimize.applied": "適用済み",
    "optimize.generation": "世代",
    "optimize.generationPending": "適用時に確定します",
    "optimize.dialog.title": "適用の確認",
    "optimize.dialog.lead": "{count} 件のファイルを適用しますか。バックアップは世代ごとに残ります。",
    "optimize.dialog.wouldApply": "適用するファイル",
    "optimize.dialog.backups": "バックアップはプランの隣に世代ごとの場所に残り、上書きされません。",
    "optimize.dialog.confirm": "適用する",
    "optimize.dialog.cancel": "取り止める（プランは保持）",
    "optimize.dialog.kept": "取り止めました。プランは保持され、何も変更されませんでした。",
    "optimize.notice.frozen": "Frozen モードのため適用は無効です。",
    "optimize.notice.copied": "CLI コマンドをコピーしました。",
    "optimize.copyCli": "CLI コマンドをコピー",
    "cleanup.open": "整理する",
    "cleanup.title": "整理",
    "cleanup.plans": "プラン",
    "cleanup.backups": "バックアップ",
    "cleanup.empty": "保存された項目はありません。",
    "cleanup.keep": "世代ごとに残す件数",
    "cleanup.refresh": "一覧を更新する",
    "cleanup.sweep": "古い項目を消す",
    "cleanup.sweeping": "削除中...",
    "cleanup.restore": "復元する",
    "cleanup.notice.busy": "整理または最適化の実行がすでに進行中です。",
    "cleanup.notice.keep": "残す件数は0以上の整数で指定してください。",
    "cleanup.result": "結果",
    "cleanup.removed": "削除済み",
    "cleanup.kept": "保持",
    "cleanup.skipped": "スキップ",
    "cleanup.dialog.title": "復元の確認",
    "cleanup.dialog.lead": "この世代から {count} 件を復元しますか。",
    "cleanup.dialog.wouldRestore": "復元対象",
    "cleanup.dialog.external": "適用後に変更されたファイルも復元する",
    "cleanup.dialog.confirm": "復元する",
    "cleanup.dialog.cancel": "取り止める",
    "cleanup.dialog.kept": "取り止めました。世代は保持され、何も変更されませんでした。",
    "cleanup.restored": "{generation} から {count} 件を復元しました",
    "export.open": "書き出す...",
    "export.saved": "バンドルを {path} に保存しました",
    "export.saveFailed": "バンドルを保存できませんでした",
    "export.noStore": "書き出すものがありません。先に解析してください。",
    "head.size": "サイズ",
    "head.modified": "更新日時",
    "inventory.clear": "条件をクリア",
    "inventory.shown": "{shown} / {total} 件を表示",
    "inventory.noMatch": "条件に合う項目はありません。",
    "inventory.filterLabel": "絞り込み",
    "inventory.filterTextPlaceholder": "含む文字",
    "inventory.filterNumberPlaceholder": ">=100",
    "inventory.sortHint": "クリックで並び替え",
  },
};

let lang = "en";

function t(key, params) {
  const dict = DICTIONARIES[lang] || DICTIONARIES.en;
  let template = dict[key] !== undefined ? dict[key] : DICTIONARIES.en[key];
  if (template === undefined) {
    // A typo'd key must never paint the raw key into the page: warn loudly
    // and render the key, the same policy the web i18n module applies.
    console.warn("saniwalens gui i18n: missing copy for key \"" + key + "\"");
    return key;
  }
  if (params) {
    for (const name of Object.keys(params)) {
      template = template.split("{" + name + "}").join(String(params[name]));
    }
  }
  return template;
}

// en/ja key symmetry, self-inspected at boot (the CP932 gate walks the ja
// literals; this assert is the en-side counterpart the web parity test
// provides for the web assets, which this window-bound module cannot offer
// to Node).
function assertDictionaryParity() {
  const en = Object.keys(DICTIONARIES.en).sort();
  const ja = Object.keys(DICTIONARIES.ja).sort();
  const enOnly = en.filter((key) => !ja.includes(key));
  const jaOnly = ja.filter((key) => !en.includes(key));
  if (enOnly.length > 0 || jaOnly.length > 0) {
    console.error("saniwalens gui i18n: en/ja key sets differ", { enOnly, jaOnly });
  }
}

// --- DOM helpers ----------------------------------------------------------

function byId(id) {
  const node = document.getElementById(id);
  if (!node) throw new Error("missing element: #" + id);
  return node;
}

function el(tag, className, text) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text !== undefined && text !== null) node.textContent = text;
  return node;
}

function errorText(err) {
  if (typeof err === "string") return err;
  if (err instanceof Error) return err.message;
  try {
    return JSON.stringify(err);
  } catch {
    return String(err);
  }
}

function fmtInt(value) {
  if (value === null || value === undefined) return "-";
  return Number(value).toLocaleString(lang === "ja" ? "ja-JP" : "en-US");
}

// --- transcript root pure helpers (Slice 3a) ---------------------------------
//
// Dependency-free on purpose: scripts/smoke-gui-wiring.mjs extracts these two
// functions out of the source text and executes them under Node (no browser
// here), so they must never touch t(), the DOM, or the bridge.

// The dialog plugin answers `open` with an array (single-select included) or
// null on cancel; a bare string is tolerated so a future shape cannot wedge
// the picker.
function coerceDialogSelection(value) {
  if (value === null || value === undefined) return null;
  const first = Array.isArray(value) ? value[0] : value;
  if (typeof first !== "string" || first === "") return null;
  return first;
}

// The tauri://drag-drop payload carries the dropped paths ({paths,
// position} in Tauri v2; a bare array is tolerated). The first path becomes
// the root candidate; anything else is not a drop to act on.
function coerceDropPayload(payload) {
  if (payload === null || payload === undefined) return null;
  const paths = Array.isArray(payload) ? payload : payload.paths;
  if (!Array.isArray(paths) || paths.length === 0) return null;
  if (typeof paths[0] !== "string" || paths[0] === "") return null;
  return paths[0];
}

// Map a backend root-validation refusal to its localized notice. The backend
// prefixes every root refusal with "parse projects root: " (lib.rs), so the
// match keys on the library's own phrases ("path is empty",
// "projects root does not exist: <path>",
// "projects root is not a directory: <path>"). Anything else — a downstream
// CLI refusal such as "no opencode database at ..." — is not a
// root-validation failure: null means the caller shows the backend wording
// through textContent instead of a dictionary key.
function mapRootError(message) {
  const text = typeof message === "string" ? message : String(message);
  if (text.includes("path is empty")) {
    return { key: "root.error.empty", path: null };
  }
  const missingMarker = "projects root does not exist: ";
  const missingAt = text.indexOf(missingMarker);
  if (missingAt !== -1) {
    const path = text.slice(missingAt + missingMarker.length).trim();
    return { key: "root.error.missing", path: path === "" ? null : path };
  }
  const notDirMarker = "projects root is not a directory: ";
  const notDirAt = text.indexOf(notDirMarker);
  if (notDirAt !== -1) {
    const path = text.slice(notDirAt + notDirMarker.length).trim();
    return { key: "root.error.notDir", path: path === "" ? null : path };
  }
  return null;
}

// One view section: a heading plus any number of pre-built children.
function section(titleKey, children) {
  const box = el("section", "view-section");
  box.appendChild(el("h2", "section-heading", t(titleKey)));
  for (const child of children) box.appendChild(child);
  return box;
}

function cardRow(cards) {
  const row = el("div", "card-row");
  for (const [label, value] of cards) {
    const card = el("div", "card");
    card.appendChild(el("span", "card-label", label));
    card.appendChild(el("span", "card-value", typeof value === "number" ? fmtInt(value) : String(value)));
    row.appendChild(card);
  }
  return row;
}

// Build a table from column specs and rows. Columns carry `numeric` (right
// aligned tabular numerals) and `wrap` (break long backend strings). Every
// cell reaches the DOM through textContent.
function dataTable(columns, rows) {
  const wrap = el("div", "table-wrap");
  const table = el("table");
  const head = el("thead");
  const headRow = el("tr");
  for (const column of columns) {
    const th = el("th", column.numeric ? "num" : undefined, column.label);
    headRow.appendChild(th);
  }
  head.appendChild(headRow);
  table.appendChild(head);
  const body = el("tbody");
  for (const row of rows) {
    const tr = el("tr");
    row.forEach((value, index) => {
      const column = columns[index];
      const td = el("td", (column.numeric ? "num " : "") + (column.wrap ? "wrap" : ""));
      if (value === null || value === undefined || value === "") {
        td.textContent = "-";
      } else if (column.numeric && typeof value === "number") {
        td.textContent = fmtInt(value);
      } else {
        td.textContent = String(value);
      }
      tr.appendChild(td);
    });
    body.appendChild(tr);
  }
  table.appendChild(body);
  wrap.appendChild(table);
  return wrap;
}

function tableNote(text) {
  return el("p", "table-note", text);
}

function tokenSum(rows, field) {
  let total = 0;
  for (const row of rows) {
    if (typeof row[field] === "number") total += row[field];
  }
  return total;
}

// --- state ----------------------------------------------------------------

const dom = {};
let lastMeta = null;
let activeView = "doctor";
let viewSeq = 0;
let analyzeRunning = false;
// The picked transcript-root override (Slice 3a): frontend-owned, the
// backend keeps no root state. null is the default (the invoke omits the
// arg, so the backend resolves recorded-or-default); a string is the
// one-shot override sent as projectsRoot until the user clears it.
let pickedRoot = null;
// The last root an Analyze accepted: a refused override reverts to this,
// never silently to the default.
let committedRoot = null;
// --- optimize panel state (Slice 3b Task B) ----------------------------------
let showingOptimize = false;
let optimizeRunning = false;
// One progress-log line for the plan phase (the first `optimize-plan` frame
// of a run); later frames only tick the button label in place.
let optimizeProgressLogged = false;
// The last good plan payload (OptimizePlanPayload camelCase); null until the
// first successful plan run. The checked applicable paths (apply side).
let currentPlan = null;
let selectedPaths = new Set();
// The last successful apply outcome, kept to re-render the result on a
// language switch (the payload itself is language-independent).
let lastApplyOutcome = null;
// --- cleanup screen state (Slice 3b Task C) -----------------------------------
// The rail導線 and [hidden] panel mirror the optimize screen. The last good
// listing (CleanupPayload camelCase) re-renders on a language switch; the
// sweep never stores a victim list — it only passes `keep`, and the backend
// keeps the newest per area (the Task A pin).
let showingCleanup = false;
let cleanupRunning = false;
let lastCleanup = null;

// --- live run indicator ------------------------------------------------------
//
// A busy counter (analyze / plan / apply / sweep / rollback overlap, so one
// counter instead of per-flow flags) drives the CSS-only spinner, and a 1s
// ticker drives the elapsed counter. DOM + clock only: no backend strings,
// so nothing here needs pinning beyond the progress.elapsed dictionary key.
let busyCount = 0;
let busySince = 0;
let elapsedTimer = null;

function updateElapsed() {
  const secs = Math.max(0, Math.round((Date.now() - busySince) / 1000));
  for (const node of [dom.progressElapsed, dom.optimizeElapsed]) {
    if (!node) continue;
    node.textContent = t("progress.elapsed", { count: secs });
    node.hidden = false;
  }
}

function setBusy(on) {
  busyCount = Math.max(0, busyCount + (on ? 1 : -1));
  const busy = busyCount > 0;
  for (const node of [dom.progressSpinner, dom.optimizeSpinner]) {
    if (node) node.hidden = !busy;
  }
  if (busy && elapsedTimer === null) {
    busySince = Date.now();
    updateElapsed();
    elapsedTimer = setInterval(updateElapsed, 1000);
  } else if (!busy && elapsedTimer !== null) {
    clearInterval(elapsedTimer);
    elapsedTimer = null;
    for (const node of [dom.progressElapsed, dom.optimizeElapsed]) {
      if (node) node.hidden = true;
    }
  }
}

// --- panels ----------------------------------------------------------------

function showErrorPanel(message) {
  // An ok:false response with an empty error string still says something
  // (tiny-fix g7): fall back instead of painting an empty panel.
  dom.errorMessage.textContent = message || t("error.unknown");
  dom.errorPanel.hidden = false;
  dom.emptyPanel.hidden = true;
  dom.viewStage.replaceChildren();
}

function hideErrorPanel() {
  dom.errorPanel.hidden = true;
  dom.errorMessage.textContent = "";
}

function showEmptyPanel(title, hint) {
  dom.emptyTitle.textContent = title;
  dom.emptyHint.textContent = hint;
  dom.emptyPanel.hidden = false;
  dom.viewStage.replaceChildren();
}

// --- rail ------------------------------------------------------------------

function applyStaticI18n() {
  document.documentElement.lang = lang;
  for (const node of document.querySelectorAll("[data-i18n]")) {
    node.textContent = t(node.dataset.i18n);
  }
  for (const node of document.querySelectorAll("[data-i18n-placeholder]")) {
    node.placeholder = t(node.dataset.i18nPlaceholder);
  }
  for (const button of dom.langButtons) {
    button.classList.toggle("is-active", button.dataset.lang === lang);
  }
}

function setLang(next) {
  lang = DICTIONARIES[next] ? next : "en";
  applyStaticI18n();
  renderStoreStatus();
  renderRoot();
  renderExportNotice();
  // Rebuild scope labels in the new language, keeping the current value.
  if (dom.scopeInput && dom.scopeInput.options) loadScopeOptions();
}

function initHarnessSelect(meta) {
  dom.harnessSelect.replaceChildren();
  for (const option of meta.availableHarnesses) {
    const optionNode = document.createElement("option");
    optionNode.value = option.id;
    optionNode.textContent = option.displayName;
    dom.harnessSelect.appendChild(optionNode);
  }
  dom.harnessSelect.value = meta.harness;
}

// Store identity comes from get_meta; the view responses contribute the
// window-filtered counts (setCounts).
function renderStoreStatus() {
  if (!lastMeta) return;
  dom.storePath.textContent = lastMeta.storePath;
  dom.revealButton.hidden = !lastMeta.storeExists;
  dom.storeAnalyzedAt.textContent = lastMeta.analyzedAt || "-";
  if (!lastMeta.storeExists) {
    dom.storeSessions.textContent = "-";
    dom.storeProjects.textContent = "-";
  }
}

function setCounts(storeExists, sessions, projects) {
  dom.storeSessions.textContent = storeExists ? fmtInt(sessions) : "-";
  dom.storeProjects.textContent = storeExists ? fmtInt(projects) : "-";
}

// --- scope picker ------------------------------------------------------------
//
// The scope is machine syntax ("global | project | project:<project>"), never
// prose: option labels are localized, values are not. `project` here is the
// store's normalized project value the ScopeFilter matches on — for opencode
// the session directory itself, for Claude Code the folded projects slug —
// while `root` is the real directory project config is read from. Candidates
// come from the `list_projects` IPC (busiest first); the static three always
// stay selectable even before the first Analyze.
function currentScope() {
  const raw = dom.scopeInput && typeof dom.scopeInput.value === "string" ? dom.scopeInput.value : "";
  return raw.trim();
}

function scopeOptionLabel(entry) {
  const count = " (" + entry.sessions + ")";
  if (!entry.root || entry.root === entry.project) return entry.project + count;
  return entry.project + " / " + entry.root + count;
}

function buildScopeOptions(entries) {
  const kept = currentScope();
  dom.scopeInput.replaceChildren();
  const fixed = [
    ["", t("scope.all")],
    ["global", t("scope.global")],
    ["project", t("scope.projects")],
  ];
  for (const [value, label] of fixed) {
    const node = document.createElement("option");
    node.value = value;
    node.textContent = label;
    dom.scopeInput.appendChild(node);
  }
  if (entries.length === 0) {
    const node = document.createElement("option");
    node.value = "";
    node.textContent = t("scope.noProjects");
    node.disabled = true;
    dom.scopeInput.appendChild(node);
  }
  for (const entry of entries) {
    const node = document.createElement("option");
    node.value = "project:" + entry.project;
    node.textContent = scopeOptionLabel(entry);
    node.title = entry.root || entry.project;
    dom.scopeInput.appendChild(node);
  }
  const values = new Set(Array.from(dom.scopeInput.options).map((o) => o.value));
  dom.scopeInput.value = values.has(kept) ? kept : "";
}

async function loadScopeOptions() {
  const harness = dom.harnessSelect && dom.harnessSelect.value ? dom.harnessSelect.value : undefined;
  let entries = [];
  try {
    entries = await invoke("list_projects", { harness: harness || undefined }) || [];
  } catch {
    entries = [];
  }
  buildScopeOptions(Array.isArray(entries) ? entries : []);
}

// --- view loading (race-guarded) --------------------------------------------

async function loadCurrentView() {
  const reqId = ++viewSeq;
  hideErrorPanel();
  if (activeView === "sql") {
    // The SQL tab is a query panel, not a get_view response: the schema
    // preloads here and the run rides its own button.
    await loadSqlPanel(reqId);
    return;
  }
  if (activeView === "config") {
    // The config tab is an editor, not a get_view response: the file loads
    // here and the save rides its own button.
    await loadConfigPanel(reqId);
    return;
  }
  const params = { view: activeView };
  const harness = dom.harnessSelect.value;
  if (harness) params.harness = harness;
  // Scope values ("", "global", "project", "project:<project>") are machine
  // syntax, never prose: they stay untranslated by decision (tiny-fix g13),
  // so only the option labels carry data-i18n keys.
  const scope = currentScope();
  if (scope) params.scope = scope;
  const last = dom.windowLast.value.trim();
  if (last) params.last = last;
  const since = dom.windowSince.value.trim();
  if (since) params.since = since;
  const until = dom.windowUntil.value.trim();
  if (until) params.until = until;
  try {
    const response = await invoke("get_view", params);
    if (reqId !== viewSeq) return; // a newer request superseded this one
    renderViewResponse(response);
  } catch (err) {
    if (reqId !== viewSeq) return;
    showErrorPanel(errorText(err));
  }
}

function renderViewResponse(response) {
  setCounts(response.storeExists, response.sessionCount, response.projectCount);
  if (!response.storeExists) {
    // A missing store is the clean empty state guiding to Analyze — the
    // backend answers with the web's store_exists/empty contract, never an
    // error, so the window never turns it into one.
    showEmptyPanel(t("empty.noStore.title"), t("empty.noStore.hint"));
    return;
  }
  if (response.empty) {
    showEmptyPanel(t("empty.noData.title"), t("empty.noData.hint"));
    return;
  }
  hideErrorPanel();
  dom.emptyPanel.hidden = true;
  const render = VIEW_RENDERERS[response.view];
  if (!render) {
    showErrorPanel("unknown view: " + String(response.view));
    return;
  }
  dom.viewStage.replaceChildren(render(response.payload));
}

// --- view renderers ---------------------------------------------------------

function surfaceRow(categoryKey, surface) {
  return [
    t(categoryKey),
    surface.kind,
    surface.id,
    surface.startup_tokens,
    surface.on_demand_tokens,
  ];
}

function renderDoctor(payload) {
  const frag = document.createDocumentFragment();
  const global = payload.global;
  if (global) {
    const cards = [
      [t("card.mainOut"), global.main_out],
      [t("card.subTokens"), global.sub_tokens],
      [t("card.subAgents"), global.sub_agents],
      [t("card.configTokens"), global.config_tokens],
      [t("card.floor"), global.floor],
    ];
    if (global.cd_pct !== null && global.cd_pct !== undefined) {
      cards.push([t("card.cdPct"), global.cd_pct + "%"]);
    }
    if (global.steer_pct !== null && global.steer_pct !== undefined) {
      cards.push([t("card.steerPct"), global.steer_pct + "%"]);
    }
    if (global.correct_pct !== null && global.correct_pct !== undefined) {
      cards.push([t("card.correctPct"), global.correct_pct + "%"]);
    }
    const surfaces = [
      ...global.unused.map((surface) => surfaceRow("findings.unused", surface)),
      ...global.always_on_heavy.map((surface) => surfaceRow("findings.alwaysOnHeavy", surface)),
    ];
    frag.appendChild(section("section.global", [
      cardRow(cards),
      dataTable(
        [
          { label: t("head.agent") },
          { label: t("head.runs"), numeric: true },
          { label: t("head.outTokens"), numeric: true },
        ],
        global.agents.map((agent) => [
          agent.agent || t("agent.unknown"),
          agent.runs,
          agent.out_tokens,
        ]),
      ),
      dataTable(
        [
          { label: t("head.friction"), wrap: true },
          { label: t("head.count"), numeric: true },
          { label: t("head.projects"), numeric: true },
        ],
        global.friction_global.map((category) => [
          category.label,
          category.count,
          category.projects,
        ]),
      ),
      dataTable(
        [
          { label: t("head.finding") },
          { label: t("head.kind") },
          { label: t("head.surface"), wrap: true },
          { label: t("head.startupTokens"), numeric: true },
          { label: t("head.onDemandTokens"), numeric: true },
        ],
        surfaces,
      ),
    ]));
  }
  frag.appendChild(section("section.projects", [
    dataTable(
      [
        { label: t("head.project"), wrap: true },
        { label: t("head.root"), wrap: true },
        { label: t("head.friction"), numeric: true },
        { label: t("head.count"), numeric: true },
        { label: t("head.thrash"), numeric: true },
        { label: t("head.unused"), numeric: true },
        { label: t("head.alwaysOnHeavy"), numeric: true },
      ],
      payload.projects.map((project) => [
        project.project,
        project.root,
        project.friction.length,
        project.friction.reduce((sum, category) => sum + category.count, 0),
        project.thrash.length,
        project.unused.length,
        project.always_on_heavy.length,
      ]),
    ),
  ]));
  return frag;
}

function savingsLabel(kind) {
  const key = "savings." + kind;
  const label = t(key);
  return label === key ? String(kind) : label;
}

function renderWaste(payload) {
  const frag = document.createDocumentFragment();
  frag.appendChild(cardRow([
    [t("card.wedges"), payload.wedges.length],
    [t("card.unknownModes"), payload.unknown_load_modes.count],
    [t("card.unresolvedRules"), payload.unresolved_rules.length],
  ]));
  frag.appendChild(dataTable(
    [
      { label: t("head.wedge"), wrap: true },
      { label: t("head.kind"), wrap: true },
      { label: t("head.surface"), wrap: true },
      { label: t("head.scope"), wrap: true },
      { label: t("head.project"), wrap: true },
      { label: t("head.savings") },
      { label: t("head.savingsTokens"), numeric: true },
      { label: t("head.uses"), numeric: true },
      { label: t("head.suggestion"), wrap: true },
    ],
    payload.wedges.map((wedge) => [
      wedge.wedge,
      wedge.kind,
      wedge.id,
      wedge.scope,
      wedge.project,
      savingsLabel(wedge.savings),
      wedge.savings_tokens,
      wedge.uses,
      wedge.suggestion,
    ]),
  ));
  if (payload.unknown_load_modes.labels.length > 0) {
    frag.appendChild(tableNote(t("note.unknownModes", {
      labels: payload.unknown_load_modes.labels.join(", "),
    })));
  }
  if (payload.unresolved_rules.length > 0) {
    frag.appendChild(tableNote(t("note.unresolvedRules", {
      labels: payload.unresolved_rules.join(", "),
    })));
  }
  return frag;
}

// --- inventory view (目録): client-side filter + sort ------------------------
//
// State lives at module scope so a re-render (language switch, window change)
// keeps the user's filters and sort. The clear button resets both.
let inventorySort = { column: null, dir: "asc" };
let inventoryFilters = {};

// Pure inventory view transform: per-column filters (text = case-insensitive
// substring; numeric = comparison such as ">=100", "<5", "=0" or a bare
// number) then sorting (missing values stay last in either direction; the
// original order breaks ties). Pure so the smoke script can pin it under Node.
function applyInventoryView(surfaces, columns, filters, sort) {
  const numericKeys = new Set();
  for (const column of columns) {
    if (column.numeric) numericKeys.add(column.key);
  }
  const active = [];
  for (const column of columns) {
    const raw = filters[column.key];
    if (typeof raw === "string" && raw.trim() !== "") active.push(column);
  }
  const kept = [];
  for (let i = 0; i < surfaces.length; i += 1) {
    const surface = surfaces[i];
    let ok = true;
    for (const column of active) {
      const raw = filters[column.key].trim();
      const value = surface[column.key];
      if (numericKeys.has(column.key)) {
        const match = /^(>=|<=|>|<|=)?\s*(-?\d+(?:\.\d+)?)$/.exec(raw);
        if (!match || value === null || value === undefined || value === "") {
          ok = false;
          break;
        }
        const n = Number(value);
        const target = Number(match[2]);
        const op = match[1] || "=";
        if (op === ">=") ok = n >= target;
        else if (op === "<=") ok = n <= target;
        else if (op === ">") ok = n > target;
        else if (op === "<") ok = n < target;
        else ok = n === target;
        if (!ok) break;
      } else {
        const text = value === null || value === undefined ? "" : String(value);
        if (!text.toLowerCase().includes(raw.toLowerCase())) {
          ok = false;
          break;
        }
      }
    }
    if (ok) kept.push({ surface, index: i });
  }
  if (sort && sort.column) {
    const key = sort.column;
    const numeric = numericKeys.has(key);
    const dir = sort.dir === "desc" ? -1 : 1;
    kept.sort((left, right) => {
      const a = left.surface[key];
      const b = right.surface[key];
      const aMissing = a === null || a === undefined || a === "";
      const bMissing = b === null || b === undefined || b === "";
      if (aMissing || bMissing) {
        if (aMissing && bMissing) return left.index - right.index;
        return aMissing ? 1 : -1;
      }
      let cmp;
      if (numeric) {
        cmp = Number(a) - Number(b);
      } else {
        const sa = String(a).toLowerCase();
        const sb = String(b).toLowerCase();
        cmp = sa < sb ? -1 : sa > sb ? 1 : 0;
      }
      if (cmp === 0) return left.index - right.index;
      return cmp * dir;
    });
  }
  return kept.map((entry) => entry.surface);
}

function inventoryColumns() {
  return [
    { key: "kind", label: t("head.kind") },
    { key: "id", label: t("head.surface"), wrap: true },
    { key: "scope", label: t("head.scope"), wrap: true },
    { key: "project", label: t("head.project"), wrap: true },
    { key: "static_tokens", label: t("head.staticTokens"), numeric: true },
    { key: "startup_tokens", label: t("head.startupTokens"), numeric: true },
    { key: "uses", label: t("head.uses"), numeric: true },
    { key: "load_mode", label: t("head.loadMode") },
    { key: "status", label: t("head.status") },
  ];
}

function renderInventory(payload) {
  const columns = inventoryColumns();
  const frag = document.createDocumentFragment();
  frag.appendChild(cardRow([
    [t("card.surfaces"), payload.surfaces.length],
    [t("card.staticTotal"), tokenSum(payload.surfaces, "static_tokens")],
    [t("card.startupTotal"), tokenSum(payload.surfaces, "startup_tokens")],
  ]));

  const toolbar = el("div", "field-row inventory-toolbar");
  const shownNote = el("span", "table-note");
  const clearButton = el("button", "root-button", t("inventory.clear"));
  clearButton.type = "button";
  toolbar.appendChild(shownNote);
  toolbar.appendChild(clearButton);
  frag.appendChild(toolbar);

  const wrap = el("div", "table-wrap");
  const table = document.createElement("table");
  const thead = document.createElement("thead");
  const sortRow = document.createElement("tr");
  const filterRow = el("tr", "inventory-filter-row");
  const body = document.createElement("tbody");
  const headerCells = new Map();
  const filterInputs = new Map();

  for (const column of columns) {
    const th = document.createElement("th");
    if (column.numeric) th.className = "num";
    const button = el("button", "sort-button");
    button.type = "button";
    button.title = t("inventory.sortHint");
    button.addEventListener("click", () => {
      if (inventorySort.column === column.key) {
        inventorySort = {
          column: column.key,
          dir: inventorySort.dir === "asc" ? "desc" : "asc",
        };
      } else {
        inventorySort = { column: column.key, dir: "asc" };
      }
      update();
    });
    th.appendChild(button);
    sortRow.appendChild(th);
    headerCells.set(column.key, { th, button });

    const filterTh = document.createElement("th");
    if (column.numeric) filterTh.className = "num";
    const input = document.createElement("input");
    input.type = "text";
    input.className = "text-input mono inventory-filter";
    input.value = inventoryFilters[column.key] || "";
    input.placeholder = column.numeric
      ? t("inventory.filterNumberPlaceholder")
      : t("inventory.filterTextPlaceholder");
    input.setAttribute("aria-label", t("inventory.filterLabel") + ": " + column.label);
    input.autocomplete = "off";
    input.spellcheck = false;
    input.addEventListener("input", () => {
      if (input.value.trim() === "") delete inventoryFilters[column.key];
      else inventoryFilters[column.key] = input.value;
      update();
    });
    filterTh.appendChild(input);
    filterRow.appendChild(filterTh);
    filterInputs.set(column.key, input);
  }
  thead.appendChild(sortRow);
  thead.appendChild(filterRow);
  table.appendChild(thead);
  table.appendChild(body);
  wrap.appendChild(table);
  frag.appendChild(wrap);

  const emptyNote = tableNote(t("inventory.noMatch"));
  emptyNote.hidden = true;
  frag.appendChild(emptyNote);

  function update() {
    const visible = applyInventoryView(
      payload.surfaces,
      columns,
      inventoryFilters,
      inventorySort,
    );
    body.replaceChildren();
    for (const surface of visible) {
      const tr = document.createElement("tr");
      for (const column of columns) {
        const value = surface[column.key];
        const td = el("td", (column.numeric ? "num " : "") + (column.wrap ? "wrap" : ""));
        if (value === null || value === undefined || value === "") {
          td.textContent = "-";
        } else if (column.numeric && typeof value === "number") {
          td.textContent = fmtInt(value);
        } else {
          td.textContent = String(value);
        }
        tr.appendChild(td);
      }
      body.appendChild(tr);
    }
    shownNote.textContent = t("inventory.shown", {
      shown: visible.length,
      total: payload.surfaces.length,
    });
    emptyNote.hidden = visible.length !== 0;
    for (const column of columns) {
      const cell = headerCells.get(column.key);
      const active = inventorySort.column === column.key;
      const indicator = active ? (inventorySort.dir === "desc" ? " ▼" : " ▲") : "";
      cell.button.textContent = column.label + indicator;
      cell.th.setAttribute(
        "aria-sort",
        active ? (inventorySort.dir === "desc" ? "descending" : "ascending") : "none",
      );
    }
  }

  clearButton.addEventListener("click", () => {
    inventoryFilters = {};
    inventorySort = { column: null, dir: "asc" };
    for (const input of filterInputs.values()) input.value = "";
    update();
  });

  update();
  return frag;
}

function renderUsage(payload) {
  const frag = document.createDocumentFragment();
  frag.appendChild(cardRow([
    [t("card.mainOut"), payload.tokens.main_out],
    [t("card.subTokens"), payload.tokens.sub_tokens],
    [t("card.subAgents"), payload.tokens.sub_agents],
  ]));
  const split = payload.agent_split;
  frag.appendChild(tableNote(t("coverage.line", {
    knownTokens: fmtInt(split.known_tokens),
    totalTokens: fmtInt(split.total_tokens),
    knownRuns: fmtInt(split.known_runs),
    totalRuns: fmtInt(split.total_runs),
  })));
  frag.appendChild(section("section.agents", [
    dataTable(
      [
        { label: t("head.agent") },
        { label: t("head.runs"), numeric: true },
        { label: t("head.outTokens"), numeric: true },
      ],
      payload.agents.map((agent) => [
        agent.agent || t("agent.unknown"),
        agent.runs,
        agent.out_tokens,
      ]),
    ),
  ]));
  frag.appendChild(section("section.skills", [
    dataTable(
      [
        { label: t("head.skill"), wrap: true },
        { label: t("head.invocations"), numeric: true },
        { label: t("head.outTokens"), numeric: true },
        { label: t("head.ctxGrowth"), numeric: true },
        { label: t("head.durationSec"), numeric: true },
      ],
      payload.skills.map((skill) => [
        skill.skill,
        skill.invocations,
        skill.out_tokens,
        skill.ctx_growth,
        formatDurationSec(skill.duration_sec),
      ]),
    ),
  ]));
  return frag;
}

// Seconds with one decimal kept as a string so the numeric column does not
// round sub-second skill runs to 0 (tiny-fix g6: Math.round hid them).
function formatDurationSec(value) {
  if (value === null || value === undefined) return "-";
  return Number(value).toFixed(1);
}

// A judged two-window comparison straight from the payload: both sides,
// the signed delta ("n/a" when the payload claims none), the direction
// ("n/a" for the payload's snake_case "unavailable", mirroring the CLI
// table's terse label), and the snake_case reason or "-".
function metricCells(metric, formatValue) {
  const previous = formatValue(metric.previous);
  const current = formatValue(metric.current);
  let delta = "n/a";
  if (metric.delta !== null && metric.delta !== undefined) {
    delta = (metric.delta > 0 ? "+" : "") + formatValue(metric.delta);
  }
  const direction = metric.direction === "unavailable" ? "n/a" : String(metric.direction);
  const reason = metric.reason === null || metric.reason === undefined ? "-" : String(metric.reason);
  return [previous, current, delta, direction, reason];
}

function intMetricCells(metric) {
  return metricCells(metric, (value) => String(value));
}

function floatMetricCells(metric) {
  return metricCells(metric, (value) => Number(value).toFixed(1));
}

function trendColumns() {
  return [
    { label: t("head.metric") },
    { label: t("head.previous"), numeric: true },
    { label: t("head.current"), numeric: true },
    { label: t("head.delta"), numeric: true },
    { label: t("head.direction") },
    { label: t("head.reason") },
  ];
}

// The stuck burst span, the CLI table's "XmYs" form.
function formatSpanSecs(value) {
  if (value === null || value === undefined) return "-";
  const total = Number(value);
  return Math.floor(total / 60) + "m" + (total % 60) + "s";
}

function orDash(value) {
  return value === null || value === undefined || value === "" ? "-" : String(value);
}

function renderFailures(payload) {
  const frag = document.createDocumentFragment();
  frag.appendChild(cardRow([
    [t("card.total"), payload.total],
    [t("card.unknownLabels"), payload.unknown_labels.count],
  ]));
  frag.appendChild(dataTable(
    [
      { label: t("head.project"), wrap: true },
      { label: t("head.category"), wrap: true },
      { label: t("head.count"), numeric: true },
      { label: t("head.spread"), numeric: true },
      { label: t("head.suggestion"), wrap: true },
    ],
    payload.failures.map((row) => [
      orDash(row.project),
      row.category,
      row.count,
      row.spread_projects === null || row.spread_projects === undefined ? "-" : row.spread_projects,
      row.suggestion,
    ]),
  ));
  if (payload.unknown_labels.labels.length > 0) {
    frag.appendChild(tableNote(t("note.unknownLabels", {
      labels: payload.unknown_labels.labels.join(", "),
    })));
  }
  return frag;
}

function renderStuck(payload) {
  const frag = document.createDocumentFragment();
  frag.appendChild(cardRow([
    [t("card.episodes"), payload.episodes.length],
  ]));
  frag.appendChild(dataTable(
    [
      { label: t("head.project"), wrap: true },
      { label: t("head.session"), wrap: true },
      { label: t("head.file"), wrap: true },
      { label: t("head.path"), wrap: true },
      { label: t("head.edits"), numeric: true },
      { label: t("head.span"), numeric: true },
    ],
    payload.episodes.map((episode) => [
      episode.project,
      episode.session_id,
      episode.file,
      episode.path,
      episode.edits,
      formatSpanSecs(episode.span_secs),
    ]),
  ));
  return frag;
}

// Trend chart: a mapping of the src/web/assets/charts_extra.js
// renderTrendChart design into the desktop window — paired
// previous-vs-current horizontal bars with a direction badge per row,
// built with createElementNS and textContent only (no innerHTML, no
// libraries, no CDN). Cut down from web on purpose: no hover <title>
// tooltips, no reason text, no ja direction labels (the badge reuses the
// table's terse direction token, "n/a" for "unavailable"), and no
// duration_sec rows (the float formatting adds rows without new insight;
// the table below still shows them).
function svgEl(tag, attrs, text) {
  const node = document.createElementNS("http://www.w3.org/2000/svg", tag);
  if (attrs) {
    for (const name of Object.keys(attrs)) {
      const value = attrs[name];
      if (value !== null && value !== undefined) {
        node.setAttribute(name, String(value));
      }
    }
  }
  if (text !== null && text !== undefined) {
    node.textContent = String(text);
  }
  return node;
}

function legendItem(color, label) {
  const item = el("span", "legend-item");
  const swatch = el("span", "legend-swatch");
  swatch.style.background = color;
  item.appendChild(swatch);
  item.appendChild(el("span", null, label));
  return item;
}

// Flatten the trend payload into chart rows: the totals plus every
// per-kind / per-skill / per-surface comparison the tables show. Reads
// the payload's own field names (sessions, subagent_runs, sub_tokens,
// kinds[].events/out_tokens, skills[].invocations, surfaces[].events);
// no metric is recomputed here.
function trendChartRows(payload) {
  const rows = [];
  const push = (label, metric) => {
    if (metric) rows.push({ label, metric });
  };
  push("sessions", payload.sessions);
  push("subagent runs", payload.subagent_runs);
  push("subagent tokens", payload.sub_tokens);
  for (const kind of payload.kinds || []) {
    push(kind.kind + " - events", kind.events);
    if (kind.out_tokens && kind.out_tokens.reason !== "not_applicable") {
      push(kind.kind + " - out tokens", kind.out_tokens);
    }
  }
  for (const skill of payload.skills || []) {
    push(skill.skill + " - invocations", skill.invocations);
  }
  for (const surface of payload.surfaces || []) {
    push(surface.kind + ": " + surface.id + " - events", surface.events);
  }
  return rows;
}

function renderTrendChart(payload) {
  const rows = trendChartRows(payload);
  const wrap = el("div", "chart-wrap");
  if (rows.length === 0) return wrap;
  const width = 640;
  const rowH = 46;
  const labelW = 200;
  const badgeW = 90;
  const barX = labelW + 8;
  const barMax = width - barX - badgeW - 64;
  const svg = svgEl("svg", {
    viewBox: "0 0 " + width + " " + (rows.length * rowH + 8),
    class: "chart-svg",
    role: "img",
    "aria-label": t("section.chart"),
  });
  rows.forEach((row, index) => {
    const y = 4 + index * rowH;
    const group = svgEl("g", null, null);
    const label = row.label.length > 28 ? row.label.slice(0, 27) + "..." : row.label;
    group.appendChild(svgEl("text", { x: 0, y: y + 27, fill: "var(--ink)", "font-size": "12.5" }, label));
    const prev = Number(row.metric.previous) || 0;
    const curr = Number(row.metric.current) || 0;
    const rowMax = Math.max(1, prev, curr);
    const bars = [
      [prev, "var(--ink-subtle)", y + 6],
      [curr, "var(--accent)", y + 24],
    ];
    for (const bar of bars) {
      const value = bar[0];
      const barW = Math.max(value > 0 ? 2 : 0, (value / rowMax) * barMax);
      group.appendChild(svgEl("rect", { x: barX, y: bar[2], width: barW, height: 14, rx: 3, fill: bar[1] }));
      group.appendChild(svgEl("text", { x: barX + barW + 6, y: bar[2] + 11, fill: "var(--ink-muted)", "font-size": "12" }, fmtInt(value)));
    }
    const badgeX = width - badgeW;
    const direction = row.metric.direction === "unavailable" ? "n/a" : String(row.metric.direction);
    group.appendChild(svgEl("rect", { x: badgeX, y: y + 12, width: badgeW, height: 22, rx: 11, fill: "var(--bg-muted)", stroke: "var(--border)" }));
    group.appendChild(svgEl("text", { x: badgeX + badgeW / 2, y: y + 27, "text-anchor": "middle", fill: "var(--ink)", "font-size": "12" }, direction));
    svg.appendChild(group);
  });
  wrap.appendChild(svg);
  const legend = el("div", "chart-legend");
  legend.appendChild(legendItem("var(--ink-subtle)", t("head.previous")));
  legend.appendChild(legendItem("var(--accent)", t("head.current")));
  wrap.appendChild(legend);
  return wrap;
}

function renderTrend(payload) {
  const frag = document.createDocumentFragment();
  const current = payload.window.current || {};
  const previous = payload.window.previous || {};
  frag.appendChild(tableNote(t("note.trendWindows", {
    currentSince: orDash(current.since),
    currentUntil: orDash(current.until),
    previousSince: orDash(previous.since),
    previousUntil: orDash(previous.until),
  })));
  frag.appendChild(section("section.chart", [renderTrendChart(payload)]));
  const kindColumns = [
    { label: t("head.kind") },
    ...trendColumns(),
  ];
  const kindRows = [];
  for (const kind of payload.kinds) {
    kindRows.push([kind.kind, "events", ...intMetricCells(kind.events)]);
    // A point kind carries no output-token/duration comparison (the payload's
    // own NotApplicable judgment): like the CLI table, no rows for them.
    if (kind.out_tokens.reason === "not_applicable") continue;
    kindRows.push([kind.kind, "out tokens", ...intMetricCells(kind.out_tokens)]);
    kindRows.push([kind.kind, "seconds", ...floatMetricCells(kind.duration_sec)]);
  }
  if (kindRows.length > 0) {
    frag.appendChild(section("section.kinds", [dataTable(kindColumns, kindRows)]));
  }
  if (payload.skills.length > 0) {
    frag.appendChild(section("section.skills", [dataTable(
      [{ label: t("head.skill"), wrap: true }, ...trendColumns()],
      payload.skills.map((row) => [row.skill, "invocations", ...intMetricCells(row.invocations)]),
    )]));
  }
  if (payload.surfaces.length > 0) {
    frag.appendChild(section("section.surfaces", [dataTable(
      [
        { label: t("head.kind") },
        { label: t("head.surface"), wrap: true },
        ...trendColumns(),
      ],
      payload.surfaces.map((row) => [row.kind, row.id, ...intMetricCells(row.events)]),
    )]));
  }
  frag.appendChild(section("section.totals", [dataTable(
    [{ label: "total" }, ...trendColumns()],
    [
      ["sessions", ...intMetricCells(payload.sessions)],
      ["subagent runs", ...intMetricCells(payload.subagent_runs)],
      ["subagent tokens", ...intMetricCells(payload.sub_tokens)],
    ],
  )]));
  return frag;
}

function renderModels(payload) {
  const frag = document.createDocumentFragment();
  frag.appendChild(section("section.modelsMain", [dataTable(
    [
      { label: t("head.model"), wrap: true },
      { label: t("head.events"), numeric: true },
      { label: t("head.outTokens"), numeric: true },
    ],
    payload.main.map((row) => [row.model, row.events, row.out_tokens]),
  )]));
  frag.appendChild(section("section.modelsSub", [dataTable(
    [
      { label: t("head.model"), wrap: true },
      { label: t("head.runs"), numeric: true },
      { label: t("head.outTokens"), numeric: true },
    ],
    payload.subagents.map((row) => [row.model, row.runs, row.out_tokens]),
  )]));
  return frag;
}

function renderSessions(payload) {
  const frag = document.createDocumentFragment();
  frag.appendChild(cardRow([
    [t("card.total"), payload.sessions.length],
  ]));
  frag.appendChild(dataTable(
    [
      { label: t("head.session"), wrap: true },
      { label: t("head.project"), wrap: true },
      { label: t("head.slug"), wrap: true },
      { label: t("head.started") },
      { label: t("head.outTokens"), numeric: true },
      { label: t("head.durationSec"), numeric: true },
      { label: t("head.friction"), numeric: true },
    ],
    payload.sessions.map((row) => [
      row.session,
      row.project,
      row.slug,
      row.started_at,
      row.out_tokens,
      row.duration_sec,
      row.friction,
    ]),
  ));
  return frag;
}

function renderPrompts(payload) {
  const frag = document.createDocumentFragment();
  frag.appendChild(cardRow([
    [t("card.total"), payload.total],
    [t("card.pruned"), payload.pruned_prompts],
  ]));
  frag.appendChild(section("section.behaviors", [dataTable(
    [
      { label: t("head.behavior"), wrap: true },
      { label: t("head.count"), numeric: true },
      { label: t("head.share"), numeric: true },
    ],
    payload.behaviors.map((row) => [row.behavior, row.count, row.share_pct + "%"]),
  )]));
  frag.appendChild(section("section.candidates", [dataTable(
    [
      { label: t("head.candidate"), wrap: true },
      { label: t("head.count"), numeric: true },
      { label: t("head.example"), wrap: true },
      { label: t("head.from"), wrap: true },
    ],
    // sources arrives capped at 10 entries (total_sources is serde(skip),
    // so the wire never carries it): join what the payload carries.
    payload.candidates.map((row) => [
      row.template,
      row.count,
      row.example,
      row.sources.join(", "),
    ]),
  )]));
  return frag;
}

// Live refs into the SQL panel; set by renderSqlPanel, read by the run
// handler. The panel renders fresh on every tab open, so stale refs never
// outlive their stage.
let sqlEls = null;
let sqlReqId = 0;

// One JSON cell as table text: objects stringify, everything else rides the
// table's own null/number shaping through textContent.
function sqlCellText(value) {
  if (value !== null && typeof value === "object") return JSON.stringify(value);
  return value;
}

// Classify a rejected query into dictionary copy: known refusal shapes get a
// localized headline, everything else surfaces verbatim.
function mapSqlError(message) {
  const text = String(message);
  if (/timed out|timeout/i.test(text)) return t("sql.error.timeout");
  if (/read-only|readonly|not authorized/i.test(text)) return t("sql.error.writeRefused");
  return text;
}

// The SQL panel: schema list, query box, run button, results region. Takes
// the get_sql_schema payload — registered in VIEW_RENDERERS for the registry
// pin, but driven by loadSqlPanel, never by a get_view response.
function renderSqlPanel(schema) {
  const frag = document.createDocumentFragment();
  const schemaBox = el("div");
  schemaBox.id = "sql-schema";
  schemaBox.appendChild(section("section.sqlSchema", [dataTable(
    [
      { label: t("sql.headType") },
      { label: t("sql.headName"), wrap: true },
    ],
    schema.objects.map((object) => [object.object_type, object.name]),
  )]));
  frag.appendChild(schemaBox);
  const queryLabel = el("label", "field-label", t("sql.queryLabel"));
  queryLabel.setAttribute("for", "sql-query");
  frag.appendChild(queryLabel);
  const queryBox = el("textarea", "text-input mono");
  queryBox.id = "sql-query";
  queryBox.rows = 4;
  queryBox.setAttribute("autocomplete", "off");
  queryBox.setAttribute("spellcheck", "false");
  frag.appendChild(queryBox);
  const runRow = el("div", "field-row optimize-actions");
  const runButton = el("button", "analyze-button", t("sql.run"));
  runButton.id = "sql-run";
  runButton.type = "button";
  runButton.addEventListener("click", onSqlRunClick);
  runRow.appendChild(runButton);
  frag.appendChild(runRow);
  frag.appendChild(el("p", "table-note", t("sql.schemaHint")));
  const results = el("div");
  results.id = "sql-results";
  frag.appendChild(results);
  sqlEls = { query: queryBox, run: runButton, results };
  return frag;
}

async function loadSqlPanel(reqId) {
  dom.emptyPanel.hidden = true;
  try {
    const harness = dom.harnessSelect.value || undefined;
    const schema = await invoke("get_sql_schema", harness ? { harness } : {});
    if (reqId !== viewSeq) return;
    setCounts(schema.storeExists, schema.sessionCount, schema.projectCount);
    if (!schema.storeExists) {
      showEmptyPanel(t("empty.noStore.title"), t("empty.noStore.hint"));
      return;
    }
    hideErrorPanel();
    dom.emptyPanel.hidden = true;
    dom.viewStage.replaceChildren(VIEW_RENDERERS.sql(schema));
  } catch (err) {
    if (reqId !== viewSeq) return;
    showErrorPanel(errorText(err));
  }
}

function renderSqlResults(response) {
  sqlEls.results.replaceChildren();
  const lines = [t("sql.rowCount", { count: response.rowCount })];
  if (response.truncated) lines.push(t("sql.truncated", { limit: response.limit }));
  sqlEls.results.appendChild(el("p", "table-note", lines.join(" ")));
  const columns = response.columns.map((name) => ({ label: name, wrap: true }));
  sqlEls.results.appendChild(dataTable(
    columns,
    response.rows.map((row) => row.map(sqlCellText)),
  ));
}

async function onSqlRunClick() {
  hideErrorPanel();
  if (!sqlEls) return;
  const query = sqlEls.query.value;
  if (!query.trim()) {
    showErrorPanel(t("sql.emptyQuery"));
    return;
  }
  const myRun = ++sqlReqId;
  sqlEls.run.disabled = true;
  try {
    const harness = dom.harnessSelect.value || undefined;
    const response = await invoke("run_sql_query", harness ? { harness, query } : { query });
    if (myRun !== sqlReqId) return;
    renderSqlResults(response);
  } catch (err) {
    if (myRun !== sqlReqId) return;
    showErrorPanel(mapSqlError(err && err.message !== undefined ? err.message : err));
  } finally {
    if (myRun === sqlReqId && sqlEls) sqlEls.run.disabled = false;
  }
}

// --- config panel (PBI 15) --------------------------------------------------
//
// The config.toml editor: reads through get_config, saves through
// save_config. Both ride the PBI-10 shared lib path backend-side, so the
// window never reimplements validation or the line-preserving upsert. The
// panel renders dynamically into the shared view stage (uniform tab
// behavior), like the SQL panel.

// Live refs into the config panel; set by renderConfigPanel, read by the
// save handler. The panel re-renders from configDraft on every tab open,
// profile add, save, and language switch, so unsaved edits live in the
// draft, never in the DOM.
let configEls = null;
let configSaving = false;
// The last good config payload (ConfigPayload camelCase); null until the
// first successful load.
let lastConfig = null;
// The editable draft: harness, language, and profile rows plus the pending
// new-profile row. Change listeners sync the DOM into it; the save handler
// is its only reader.
let configDraft = null;

// A get_config payload becomes the editable draft. Dependency-free on
// purpose: scripts/smoke-gui-wiring.mjs extracts this function out of the
// source text and executes it under Node (no browser here), so it must
// never touch t(), the DOM, or the bridge.
function configDraftFromResponse(config) {
  const rawProfiles = config && config.profiles && typeof config.profiles === "object"
    ? config.profiles
    : {};
  const profiles = Object.entries(rawProfiles).map(([name, p]) => ({
    name,
    harness: (p && p.harness) || "claude",
  }));
  profiles.sort((a, b) => (a.name < b.name ? -1 : a.name > b.name ? 1 : 0));
  return {
    path: (config && config.path) || null,
    defaultHarness:
      (config && config.defaultHarness) || (config && config.resolvedDefaultHarness) || "claude",
    language: (config && config.language) || (config && config.resolvedLanguage) || "en",
    profiles,
    newName: "",
    newHarness: "claude",
  };
}

// Classify a refused save into its dictionary key: known refusal shapes get
// a localized notice, everything else surfaces verbatim. Dependency-free
// like configDraftFromResponse: returns the key (or null), the caller runs
// it through t(). The backend prefixes every refusal with "save config: ",
// so the match keys on the shared ConfigUpdateError wording, never on the
// prefix.
function mapConfigError(message) {
  const text = typeof message === "string" ? message : String(message);
  if (/unknown harness/.test(text)) return "config.error.invalidHarness";
  if (/unknown language/.test(text)) return "config.error.invalidLanguage";
  if (/invalid profile name/.test(text)) return "config.error.invalidProfile";
  if (/frozen/.test(text)) return "config.error.frozen";
  if (/no config file location/.test(text)) return "config.pathMissing";
  return null;
}

// The harness options for the panel selects: the live registry from
// get_meta when it landed, the canonical triple otherwise.
function configHarnessOptions() {
  if (
    lastMeta &&
    Array.isArray(lastMeta.availableHarnesses) &&
    lastMeta.availableHarnesses.length > 0
  ) {
    return lastMeta.availableHarnesses;
  }
  return [
    { id: "claude", displayName: "Claude" },
    { id: "opencode", displayName: "Opencode" },
    { id: "kilocode", displayName: "Kilocode" },
  ];
}

function setConfigNotice(message) {
  if (!configEls) return;
  configEls.notice.textContent = message || "";
  configEls.notice.hidden = !message;
}

// One labeled select bound into the draft: every change lands in
// configDraft, so a re-render (language switch, profile add) never loses an
// unsaved edit.
function configSelect(id, labelKey, options, current, onChange) {
  const frag = document.createDocumentFragment();
  const label = el("label", "field-label", t(labelKey));
  label.setAttribute("for", id);
  frag.appendChild(label);
  const select = el("select", "text-input mono");
  select.id = id;
  for (const option of options) {
    const node = document.createElement("option");
    node.value = option.id;
    node.textContent = option.displayName;
    if (option.id === current) node.selected = true;
    select.appendChild(node);
  }
  select.addEventListener("change", () => onChange(select.value));
  frag.appendChild(select);
  return { frag, select };
}

// The config editor: file path, default harness, language, profile rows
// with per-row harness selects, the new-profile row, and the save button
// with its notice. Reads only configDraft (plus the harness registry), so
// language switches re-render without a reload.
function renderConfigPanel() {
  const frag = document.createDocumentFragment();
  frag.appendChild(el("h2", "section-heading", t("config.title")));
  frag.appendChild(el("p", "table-note", t("config.description")));
  frag.appendChild(el(
    "p",
    "table-note mono",
    configDraft.path ? t("config.path", { path: configDraft.path }) : t("config.pathMissing"),
  ));
  const harness = configSelect(
    "config-harness",
    "config.defaultHarness",
    configHarnessOptions(),
    configDraft.defaultHarness,
    (value) => {
      configDraft.defaultHarness = value;
    },
  );
  frag.appendChild(harness.frag);
  const language = configSelect(
    "config-language",
    "config.language",
    [
      { id: "en", displayName: "en" },
      { id: "ja", displayName: "ja" },
    ],
    configDraft.language,
    (value) => {
      configDraft.language = value;
    },
  );
  frag.appendChild(language.frag);
  const profileRows = configDraft.profiles.map((profile) => {
    const select = document.createElement("select");
    select.className = "text-input mono";
    select.setAttribute("aria-label", t("config.profileHarness"));
    for (const option of configHarnessOptions()) {
      const node = document.createElement("option");
      node.value = option.id;
      node.textContent = option.displayName;
      if (option.id === profile.harness) node.selected = true;
      select.appendChild(node);
    }
    // The row's harness rides the DOM node until the change commits it
    // into the draft: reading select.value at save time would split the
    // draft's authority in two.
    select.addEventListener("change", () => {
      profile.harness = select.value;
    });
    return [profile.name, select];
  });
  // dataTable stringifies every cell, so the table with the embedded
  // harness selects is built by hand (the optimize preview's checkbox
  // table is the precedent): names ride textContent, selects append.
  const profilesBox = section("config.profiles", []);
  if (profileRows.length === 0) {
    profilesBox.appendChild(el("p", "table-note", t("config.noProfiles")));
  } else {
    const wrap = el("div", "table-wrap");
    const table = el("table");
    const head = el("thead");
    const headRow = el("tr");
    headRow.appendChild(el("th", null, t("config.profileName")));
    headRow.appendChild(el("th", null, t("config.profileHarness")));
    head.appendChild(headRow);
    table.appendChild(head);
    const body = el("tbody");
    for (const [name, select] of profileRows) {
      const tr = el("tr");
      tr.appendChild(el("td", null, name));
      const harnessCell = el("td");
      harnessCell.appendChild(select);
      tr.appendChild(harnessCell);
      body.appendChild(tr);
    }
    table.appendChild(body);
    wrap.appendChild(table);
    profilesBox.appendChild(wrap);
  }
  frag.appendChild(profilesBox);
  const addRow = el("div", "field-row");
  const nameInput = el("input", "text-input mono");
  nameInput.id = "config-name";
  nameInput.type = "text";
  nameInput.value = configDraft.newName;
  nameInput.placeholder = t("config.profileName");
  nameInput.setAttribute("aria-label", t("config.profileName"));
  nameInput.setAttribute("autocomplete", "off");
  nameInput.setAttribute("spellcheck", "false");
  nameInput.addEventListener("input", () => {
    configDraft.newName = nameInput.value;
  });
  addRow.appendChild(nameInput);
  const newHarness = el("select", "text-input mono");
  newHarness.id = "config-new-harness";
  newHarness.setAttribute("aria-label", t("config.profileHarness"));
  for (const option of configHarnessOptions()) {
    const node = document.createElement("option");
    node.value = option.id;
    node.textContent = option.displayName;
    if (option.id === configDraft.newHarness) node.selected = true;
    newHarness.appendChild(node);
  }
  newHarness.addEventListener("change", () => {
    configDraft.newHarness = newHarness.value;
  });
  addRow.appendChild(newHarness);
  const addButton = el("button", "root-button", t("config.profileAdd"));
  addButton.id = "config-add";
  addButton.type = "button";
  addButton.addEventListener("click", onConfigAddProfile);
  addRow.appendChild(addButton);
  frag.appendChild(addRow);
  const runRow = el("div", "field-row optimize-actions");
  const saveButton = el("button", "analyze-button", t("config.save"));
  saveButton.id = "config-save";
  saveButton.type = "button";
  saveButton.addEventListener("click", onConfigSaveClick);
  runRow.appendChild(saveButton);
  frag.appendChild(runRow);
  const notice = el("p", "table-note");
  notice.id = "config-notice";
  notice.hidden = true;
  frag.appendChild(notice);
  configEls = { save: saveButton, notice };
  return frag;
}

function onConfigAddProfile() {
  if (!configDraft) return;
  const name = (configDraft.newName || "").trim();
  // The backend refuses the same names with the same wording; the panel
  // pins the refusal early so the notice names the rule before a save.
  if (!/^[A-Za-z0-9_-]+$/.test(name)) {
    setConfigNotice(t("config.invalidName"));
    return;
  }
  const existing = configDraft.profiles.find((p) => p.name === name);
  if (existing) {
    existing.harness = configDraft.newHarness || "claude";
  } else {
    configDraft.profiles.push({ name, harness: configDraft.newHarness || "claude" });
    configDraft.profiles.sort((a, b) => (a.name < b.name ? -1 : a.name > b.name ? 1 : 0));
  }
  configDraft.newName = "";
  dom.viewStage.replaceChildren(renderConfigPanel());
}

async function loadConfigPanel(reqId) {
  dom.emptyPanel.hidden = true;
  try {
    const config = await invoke("get_config");
    if (reqId !== viewSeq) return;
    lastConfig = config;
    configDraft = configDraftFromResponse(config);
    hideErrorPanel();
    dom.emptyPanel.hidden = true;
    dom.viewStage.replaceChildren(renderConfigPanel());
  } catch (err) {
    if (reqId !== viewSeq) return;
    showErrorPanel(errorText(err));
  }
}

async function onConfigSaveClick() {
  if (!configEls || !configDraft || configSaving) return;
  configSaving = true;
  configEls.save.disabled = true;
  configEls.save.textContent = t("config.saving");
  setConfigNotice(null);
  try {
    const profiles = {};
    for (const profile of configDraft.profiles) {
      profiles[profile.name] = profile.harness;
    }
    // Tauri converts the camelCase args to the backend's snake_case names;
    // the save validates first and only then touches the file.
    const response = await invoke("save_config", {
      defaultHarness: configDraft.defaultHarness,
      language: configDraft.language,
      profiles,
    });
    lastConfig = response;
    configDraft = configDraftFromResponse(response);
    dom.viewStage.replaceChildren(renderConfigPanel());
    setConfigNotice(t("config.saved", { path: response.path || "" }));
  } catch (err) {
    // A refused save keeps the form and the draft: the notice says why,
    // nothing is lost and nothing was written.
    const message = err && err.message !== undefined ? err.message : String(err);
    const key = mapConfigError(message);
    setConfigNotice(key ? t(key) : message || t("config.saveFailed"));
  } finally {
    configSaving = false;
    if (configEls) {
      configEls.save.disabled = false;
      configEls.save.textContent = t("config.save");
    }
  }
}

const VIEW_RENDERERS = {
  doctor: renderDoctor,
  waste: renderWaste,
  inventory: renderInventory,
  usage: renderUsage,
  failures: renderFailures,
  stuck: renderStuck,
  trend: renderTrend,
  models: renderModels,
  sessions: renderSessions,
  prompts: renderPrompts,
  sql: renderSqlPanel,
  config: renderConfigPanel,
};

// --- progress ----------------------------------------------------------------

function stageLabel(stage) {
  if (stage === "done") return t("progress.done");
  if (stage === "failed") return t("progress.failed");
  // Slice 3b optimize runs reuse the shared progress event: the stage string
  // alone tells a plan run from an apply (counts-only, never bodies).
  if (stage === "optimize-plan") return t("optimize.stagePlan");
  if (stage === "optimize-apply") return t("optimize.stageApply");
  if (stage === "optimize-rollback") return t("optimize.stageRollback");
  const key = "stage." + stage;
  const label = t(key);
  // An unknown future stage name shows raw instead of the missing-key
  // placeholder: the wire vocabulary belongs to the backend.
  return label === key ? String(stage) : label;
}

// One progress frame as a single text line, for the inline optimize feed.
function progressFrameText(frame) {
  let text = frame.stage === "busy" ? t("progress.busy") : stageLabel(frame.stage);
  if (typeof frame.done === "number" && typeof frame.total === "number") {
    text += " " + fmtInt(frame.done) + " / " + fmtInt(frame.total);
  } else if (typeof frame.done === "number") {
    text += " " + fmtInt(frame.done);
  }
  if (frame.message) text += " " + frame.message;
  return text;
}

// The inline optimize-panel feed: keep the last four stage lines; frames of
// the same stage update the last line in place, so a ticking count (read
// 88/91, plan 15) never floods the list.
function updateOptimizeProgress(frame) {
  const list = dom.optimizeProgressLog;
  if (!list) return;
  const stage = String(frame.stage === undefined || frame.stage === null ? "" : frame.stage);
  const last = list.lastElementChild;
  if (last && last.dataset.stage === stage) {
    last.textContent = progressFrameText(frame);
  } else {
    const item = el("li");
    item.dataset.stage = stage;
    item.textContent = progressFrameText(frame);
    list.appendChild(item);
    while (list.children.length > 4) list.removeChild(list.firstElementChild);
  }
  dom.optimizeProgress.hidden = false;
}

function onProgressFrame(frame) {
  updateOptimizeProgress(frame);
  // Advisor tallies ride the plan button's own label (in place, no log
  // spam): the button already reads "planning" while the run holds it, so
  // the count proves the run is moving. The first frame of a run also lands
  // one line in the progress log, so a later failure has a visible plan
  // phase instead of an empty gap.
  if (frame.stage === "optimize-plan" && typeof frame.done === "number") {
    dom.optimizePlanButton.textContent = t("optimize.planning") + " " + fmtInt(frame.done);
    if (optimizeProgressLogged) return;
    optimizeProgressLogged = true;
  }
  const item = el("li");
  if (frame.stage === "done" || frame.stage === "failed") {
    item.classList.add("is-terminal-" + frame.stage);
  } else if (frame.stage === "busy") {
    // A second Analyze while one runs is benign, not a failure (tiny-fix
    // g5): neutral ink instead of the danger color.
    item.classList.add("is-terminal-busy");
  }
  item.appendChild(el("span", "stage-name", frame.stage === "busy" ? t("progress.busy") : stageLabel(frame.stage)));
  if (typeof frame.done === "number" && typeof frame.total === "number") {
    item.appendChild(document.createTextNode(" " + fmtInt(frame.done) + " / " + fmtInt(frame.total)));
  }
  if (frame.message) {
    // Backend detail text: textContent, never markup.
    item.appendChild(document.createTextNode(" " + frame.message));
  }
  dom.progressLog.appendChild(item);
  dom.progressLog.scrollTop = dom.progressLog.scrollHeight;
}

function appendProgressSummary(stats) {
  onProgressFrame({
    stage: "done",
    message: t("progress.summary", {
      sessions: stats.sessions,
      skipped: stats.skipped,
      spans: stats.spans_total,
    }),
  });
}

// --- transcript root (Slice 3a) ------------------------------------------------

// The current override, or the localized "Default" when no override is set.
// The picked root survives every analyze and view switch until the user
// clears it; only a refused override reverts (to committedRoot, in the
// analyze failure path below).
function renderRoot() {
  dom.rootPath.textContent = pickedRoot === null ? t("root.default") : pickedRoot;
  dom.rootResetButton.hidden = pickedRoot === null;
  dom.rootRerunHint.hidden = pickedRoot === committedRoot;
}

function setProjectsRoot(path) {
  pickedRoot = path;
  hideErrorPanel();
  renderRoot();
}

function onResetRootClick() {
  pickedRoot = null;
  hideErrorPanel();
  renderRoot();
}

// The folder picker: the dialog plugin's `open` through the window bridge,
// falling back to the same plugin command by name (both covered by the one
// dialog:allow-open grant). Cancel resolves to null and leaves every bit of
// root state untouched.
async function openRootPicker() {
  const options = { directory: true, multiple: false };
  const dialog = bridge.dialog;
  if (dialog && typeof dialog.open === "function") {
    return dialog.open(options);
  }
  return invoke("plugin:dialog|open", { options });
}

async function onPickRootClick() {
  let selection;
  try {
    selection = await openRootPicker();
  } catch (err) {
    showErrorPanel(errorText(err));
    return;
  }
  // Cancel (null) is not a choice: state stays exactly as it was.
  const picked = coerceDialogSelection(selection);
  if (picked === null) return;
  setProjectsRoot(picked);
}

// The one drop path: Tauri's window-level drag-drop (dragDropEnabled in
// tauri.conf.json) surfaces as tauri://drag-drop payloads. Raw DOM
// dragover/drop handlers are deliberately absent — they would compete with
// the window setting for the same gesture. Existence/directory validation
// cannot run here (no fs capability in this window); it runs at Analyze
// through the backend's own gate, which reverts a refused override with a
// localized notice, so the previous root always survives a bad drop.
async function subscribeRootDrop() {
  if (!listen) return () => {};
  try {
    const unlistenDrop = await listen("tauri://drag-drop", (event) => {
      const picked = coerceDropPayload(event && event.payload);
      if (picked === null) return;
      dom.rootDropzone.classList.remove("is-over");
      setProjectsRoot(picked);
    });
    const unlistenOver = await listen("tauri://drag-over", () => {
      dom.rootDropzone.classList.add("is-over");
    });
    const unlistenLeave = await listen("tauri://drag-leave", () => {
      dom.rootDropzone.classList.remove("is-over");
    });
    return () => {
      unlistenDrop();
      unlistenOver();
      unlistenLeave();
    };
  } catch {
    // Drop highlighting is best-effort; the picker button always works.
    return () => {};
  }
}

// --- optimize (Slice 3b Task B, plan side) --------------------------------------
//
// Rail導線 into the plan → review flow. Harness and scope ride the existing
// rail controls (the plan invoke reads them, so no second copy drifts); only
// the directives textarea lives in the panel. The preview maps the IPC
// payload through pure helpers the smoke pins under Node; the apply side
// (confirm dialog, dry-run, frozen gate) lands in the follow-up commit.

function parseDirectives(text) {
  return String(text === null || text === undefined ? "" : text)
    .split("\n")
    .map((line) => line.trim())
    .filter((line) => line !== "");
}

// The backend refuses interactive harnesses with a headless-harness wording
// (require_headless_gui in lib.rs): route that refusal to the CLI-copy notice
// instead of the generic error panel. Pure so the smoke pins the routing.
function isHeadlessRefusal(message) {
  return String(message === null || message === undefined ? "" : message).includes("headless harness");
}

// The advisor binary itself is missing (headless.rs spawn context "is it
// installed and on PATH?"): the window cannot run the plan, so like a
// headless refusal it routes to the CLI-copy notice with an explanatory
// message instead of the raw spawn error. Pure so the smoke pins it too.
function isAdvisorMissing(message) {
  return String(message === null || message === undefined ? "" : message).includes("installed and on PATH");
}

// The advisor finished but produced no readable text (`empty_plan` in
// handoff.rs): a retry or a terminal run may succeed where this one found
// nothing to write. Pure so the smoke pins it too.
function isEmptyPlan(message) {
  return String(message === null || message === undefined ? "" : message).includes("empty_plan");
}

function setOptimizeNotice(text) {
  dom.optimizeNotice.textContent = text === null || text === undefined ? "" : String(text);
  dom.optimizeNotice.hidden = text === null || text === undefined || text === "";
}

function showOptimize() {
  showingOptimize = true;
  showingCleanup = false;
  hideErrorPanel();
  dom.emptyPanel.hidden = true;
  dom.viewStage.hidden = true;
  dom.cleanupPanel.hidden = true;
  dom.optimizePanel.hidden = false;
  if (!optimizeRunning) {
    dom.optimizeProgressLog.replaceChildren();
    dom.optimizeProgress.hidden = true;
  }
  for (const tab of dom.tabs.querySelectorAll("[data-view]")) {
    tab.classList.remove("is-active");
    tab.setAttribute("aria-selected", "false");
  }
  renderOptimizePanel();
}

function returnToViews() {
  showingOptimize = false;
  showingCleanup = false;
  dom.optimizePanel.hidden = true;
  dom.cleanupPanel.hidden = true;
  dom.viewStage.hidden = false;
  for (const tab of dom.tabs.querySelectorAll("[data-view]")) {
    const selected = tab.dataset.view === activeView;
    tab.classList.toggle("is-active", selected);
    tab.setAttribute("aria-selected", selected ? "true" : "false");
  }
  loadCurrentView();
}

// Briefing is display-only (no editing in the window): the saved plan path
// plus the applicable / proposal-only counts the IPC payload carries.
function renderOptimizeBriefing(plan) {
  return section("optimize.briefing", [
    tableNote(t("optimize.planPath") + ": " + plan.planPath),
    cardRow([
      [t("optimize.previewApplicable"), plan.applicable.length],
      [t("optimize.previewProposal"), plan.proposalOnly.length],
    ]),
  ]);
}

// Added / removed line counts for one change's diff (pure so smoke can pin it).
function diffCounts(diff) {
  let added = 0;
  let removed = 0;
  for (const line of diff || []) {
    if (line.kind === "add") added += 1;
    else if (line.kind === "del") removed += 1;
  }
  return { added, removed };
}

// Long diffs are capped in the window (the saved plan file keeps the rest).
const DIFF_DISPLAY_LIMIT = 200;

// A collapsible diff for one applicable change: one block span per line so
// the whole thing reaches the DOM through textContent, never innerHTML.
function renderDiffDetails(change) {
  const details = document.createElement("details");
  details.className = "opt-diff";
  const summary = document.createElement("summary");
  summary.className = "opt-diff-summary";
  summary.textContent = t("optimize.diffShow");
  details.appendChild(summary);
  const pre = el("pre", "opt-diff-pre");
  const diff = Array.isArray(change.diff) ? change.diff : [];
  if (diff.length === 0) {
    pre.appendChild(el("span", "diff-line diff-same", t("optimize.none")));
  } else {
    for (const line of diff.slice(0, DIFF_DISPLAY_LIMIT)) {
      const kind = line.kind === "add" || line.kind === "del" ? line.kind : "same";
      const prefix = kind === "add" ? "+ " : kind === "del" ? "- " : "  ";
      const text = String(line.text === null || line.text === undefined ? "" : line.text)
        .replace(/\n$/, "");
      pre.appendChild(el("span", "diff-line diff-" + kind, prefix + text));
    }
    if (diff.length > DIFF_DISPLAY_LIMIT) {
      pre.appendChild(el("span", "diff-line diff-same",
        t("optimize.diffTruncated", { count: diff.length - DIFF_DISPLAY_LIMIT })));
    }
  }
  details.appendChild(pre);
  return details;
}

// The preview split the PBI pins: applicable rows carry a checkbox (the
// apply side reads the checked set) plus a collapsible diff so the change
// is readable before selecting it; proposal-only rows reuse dataTable and
// never offer a checkbox. Nothing is pre-selected: apply is explicit.
// Every backend string reaches the DOM via textContent.
function renderOptimizePreview(plan) {
  const frag = document.createDocumentFragment();
  if (plan.applicable.length === 0 && plan.proposalOnly.length === 0) {
    // A valid "nothing to change" verdict from the advisor: show why there
    // is nothing to apply instead of two empty tables.
    frag.appendChild(tableNote(t("optimize.noChanges")));
    return frag;
  }
  frag.appendChild(tableNote(t("optimize.previewHow")));
  const applicableBox = section("optimize.previewApplicable", []);
  if (plan.applicable.length === 0) {
    applicableBox.appendChild(tableNote(t("optimize.none")));
  } else {
    applicableBox.appendChild(tableNote(t("optimize.previewApplicableNote")));
    const list = el("ul", "opt-change-list");
    for (const change of plan.applicable) {
      const item = el("li", "opt-change");
      const head = el("div", "opt-change-head");
      const label = document.createElement("label");
      label.className = "opt-change-label";
      const box = document.createElement("input");
      box.type = "checkbox";
      box.checked = selectedPaths.has(change.path);
      box.dataset.planPath = change.path;
      box.setAttribute("aria-label", change.path);
      box.addEventListener("change", () => {
        if (box.checked) {
          selectedPaths.add(change.path);
        } else {
          selectedPaths.delete(change.path);
        }
        updateApplyState();
      });
      label.appendChild(box);
      label.appendChild(el("code", "mono opt-change-path", change.path));
      head.appendChild(label);
      const counts = diffCounts(change.diff);
      head.appendChild(el("span", "table-note opt-change-counts",
        t("optimize.diffSummary", { added: counts.added, removed: counts.removed })));
      item.appendChild(head);
      item.appendChild(renderDiffDetails(change));
      list.appendChild(item);
    }
    applicableBox.appendChild(list);
  }
  frag.appendChild(applicableBox);
  const proposalBox = section("optimize.previewProposal", []);
  if (plan.proposalOnly.length === 0) {
    proposalBox.appendChild(tableNote(t("optimize.none")));
  } else {
    proposalBox.appendChild(tableNote(t("optimize.previewProposalNote")));
    proposalBox.appendChild(dataTable(
      [
        { label: t("head.path"), wrap: true },
        { label: t("head.reason"), wrap: true },
        { label: t("head.line"), numeric: true },
      ],
      plan.proposalOnly.map((item) => [item.path, item.reason, item.line]),
    ));
  }
  frag.appendChild(proposalBox);
  return frag;
}

function renderOptimizePanel() {
  dom.optimizeBriefing.replaceChildren();
  dom.optimizePreview.replaceChildren();
  if (!currentPlan) {
    dom.optimizePreview.appendChild(tableNote(t("optimize.emptyPlan")));
    return;
  }
  dom.optimizeBriefing.appendChild(renderOptimizeBriefing(currentPlan));
  dom.optimizePreview.appendChild(renderOptimizePreview(currentPlan));
}

async function onOptimizePlanClick() {
  if (optimizeRunning) return;
  optimizeRunning = true;
  optimizeProgressLogged = false;
  setBusy(true);
  dom.optimizePlanButton.disabled = true;
  dom.optimizePlanButton.textContent = t("optimize.planning");
  setOptimizeNotice(null);
  dom.optimizeProgressLog.replaceChildren();
  dom.optimizeProgress.hidden = true;
  dom.progressPanel.hidden = false;
  let unlisten = () => {};
  try {
    unlisten = await listen(PROGRESS_EVENT, (event) => onProgressFrame(event.payload));
  } catch {
    // Progress is best-effort; the returned outcome is authoritative.
  }
  try {
    const harness = dom.harnessSelect.value;
    const scope = currentScope();
    const outcome = await invoke("run_optimize_plan", {
      harness: harness || undefined,
      scope: scope || undefined,
      directives: parseDirectives(dom.optimizeDirectives.value),
      timeout: dom.optimizeTimeout.value.trim() || undefined,
    });
    if (outcome.alreadyRunning) {
      setOptimizeNotice(t("optimize.notice.busy"));
    } else if (outcome.ok && outcome.plan) {
      currentPlan = outcome.plan;
      // Nothing is pre-selected: the user reads the diff and checks what to
      // apply. Apply selected stays inert until at least one box is checked.
      selectedPaths = new Set();
      lastApplyOutcome = null;
      dom.optimizeResult.replaceChildren();
      dom.optimizeResult.hidden = true;
      renderOptimizePanel();
      updateApplyState();
    } else {
      const message = outcome.error || t("error.unknown");
      if (isHeadlessRefusal(message)) {
        setOptimizeNotice(t("optimize.notice.headless", { harness: outcome.harness || harness }));
        showCliCopy(scope);
      } else if (isAdvisorMissing(message)) {
        setOptimizeNotice(t("optimize.notice.noAdvisor", { harness: outcome.harness || harness }));
        showCliCopy(scope);
      } else if (isEmptyPlan(message)) {
        setOptimizeNotice(t("optimize.notice.emptyPlan", { harness: outcome.harness || harness }));
        showCliCopy(scope);
      } else {
        setOptimizeNotice(message);
      }
    }
  } catch (err) {
    setOptimizeNotice(errorText(err));
  } finally {
    unlisten();
    optimizeRunning = false;
    setBusy(false);
    dom.optimizePlanButton.disabled = false;
    dom.optimizePlanButton.textContent = t("optimize.plan");
    updateApplyState();
  }
}

// --- optimize apply side (Slice 3b Task B, commit 2) ------------------------------
//
// Preview-to-IPC 写像は純関数 (smoke が Node で実行して pin): checked 集合に
// ある applicable だけが item になり、proposal-only は checkbox を持たない
// ためここに来ない。空 afterText は削除 (null body) の意味。フィールド名は
// Rust 側 DTO の camelCase に合わせる。
function buildApplyItems(plan, selectedPaths) {
  const wanted = new Set(selectedPaths);
  return plan.applicable
    .filter((change) => wanted.has(change.path))
    .map((change) => ({
      path: change.path,
      expectedSha256: change.expectedSha256,
      newBody: change.afterText === "" ? null : change.afterText,
    }));
}

// headless 拒否時の代替 CLI 行。harness 旗は付けない (CLI が既定解決する):
// 対話ハーネスで開いている窓への代替は opencode 既定での --apply 一手。
function optimizeCliCommand(scope) {
  const base = "saniwalens optimize --apply";
  const trimmed = String(scope === null || scope === undefined ? "" : scope).trim();
  return trimmed === "" ? base : base + " --scope " + trimmed;
}

// The apply button is inert while frozen (MetaPayload.frozen, read at
// refreshMeta): the backend refuses at its own entry too, so the bit is
// doubled. The cleanup sweep takes the same optimize slot the backend
// guards, so it goes inert on frozen as well — frozen never blocks the
// read-only listing, only the deletions. Frozen never touches the plan
// side — reading stays allowed.
function updateApplyState() {
  const frozen = lastMeta !== null && lastMeta.frozen === true;
  const ready = currentPlan !== null && selectedPaths.size > 0 && !optimizeRunning;
  dom.optimizeApplyButton.disabled = frozen || !ready;
  if (dom.cleanupSweepButton) {
    dom.cleanupSweepButton.disabled = frozen || cleanupRunning || optimizeRunning;
  }
  updateRollbackButtons();
  if (frozen && showingOptimize) {
    setOptimizeNotice(t("optimize.notice.frozen"));
  } else if (dom.optimizeNotice.textContent === t("optimize.notice.frozen")) {
    setOptimizeNotice(null);
  }
}

let lastCliCommand = "";

function showCliCopy(scope) {
  lastCliCommand = optimizeCliCommand(scope);
  dom.optimizeCliCommand.textContent = lastCliCommand;
  dom.optimizeCliCommand.hidden = false;
  dom.optimizeCopyCliButton.hidden = false;
}

async function onOptimizeCopyCliClick() {
  try {
    await navigator.clipboard.writeText(lastCliCommand);
    setOptimizeNotice(t("optimize.notice.copied"));
  } catch {
    // Clipboard can refuse without a gesture history: the command text sits
    // right above the button, so the wording itself is the fallback.
    setOptimizeNotice(lastCliCommand);
  }
}

let dialogOpen = false;

function openOptimizeDialog(wouldApply) {
  dom.optimizeDialogPaths.replaceChildren();
  for (const path of wouldApply) {
    dom.optimizeDialogPaths.appendChild(el("li", null, path));
  }
  dom.optimizeDialogLead.textContent = t("optimize.dialog.lead", { count: wouldApply.length });
  dom.optimizeDialogGeneration.textContent =
    t("optimize.generation") + ": " + t("optimize.generationPending");
  dialogOpen = true;
  dom.optimizeDialogOverlay.hidden = false;
  // Initial focus lands on cancel: the destructive choice is never the
  // default tab stop on open.
  dom.optimizeDialogCancel.focus();
}

function closeOptimizeDialog() {
  dialogOpen = false;
  dom.optimizeDialogOverlay.hidden = true;
}

function onOptimizeDialogCancel() {
  // Cancel keeps the plan and changes nothing (the backend's Aborted folds
  // before any slot, write, or generation): the wording and the code agree.
  closeOptimizeDialog();
  setOptimizeNotice(t("optimize.dialog.kept"));
}

function renderOptimizeResult(outcome) {
  dom.optimizeResult.replaceChildren();
  const box = section("optimize.result", [
    cardRow([[t("optimize.applied"), outcome.applied.length]]),
  ]);
  if (outcome.applied.length > 0) {
    box.appendChild(dataTable(
      [{ label: t("head.path"), wrap: true }],
      outcome.applied.map((path) => [path]),
    ));
  }
  const generation = el("p", "table-note mono", t("optimize.generation") + ": " + outcome.generation);
  generation.id = "optimize-generation";
  box.appendChild(generation);
  dom.optimizeResult.appendChild(box);
  dom.optimizeResult.hidden = false;
}

// Apply runs the validated ladder: dry-run first (confirmed, no writes) to
// surface the would-apply list into the inline dialog, then the real apply
// on confirm only. Cancel never reaches the IPC.
async function onOptimizeApplyClick() {
  if (optimizeRunning || !currentPlan) return;
  const items = buildApplyItems(currentPlan, Array.from(selectedPaths));
  if (items.length === 0) {
    setOptimizeNotice(t("optimize.selected", { count: 0 }));
    return;
  }
  optimizeRunning = true;
  setBusy(true);
  dom.optimizeApplyButton.disabled = true;
  dom.optimizeApplyButton.textContent = t("optimize.applying");
  setOptimizeNotice(null);
  updateApplyState();
  dom.progressPanel.hidden = false;
  let unlisten = () => {};
  try {
    unlisten = await listen(PROGRESS_EVENT, (event) => onProgressFrame(event.payload));
  } catch {
    // Progress is best-effort; the returned outcome is authoritative.
  }
  try {
    const harness = dom.harnessSelect.value;
    const scope = currentScope();
    const preview = await invoke("apply_optimize", {
      harness: harness || undefined,
      items,
      confirmed: true,
      dryRun: true,
    });
    if (preview.alreadyRunning) {
      setOptimizeNotice(t("optimize.notice.busy"));
    } else if (!preview.ok) {
      const message = preview.error || t("error.unknown");
      if (isHeadlessRefusal(message)) {
        setOptimizeNotice(t("optimize.notice.headless", { harness: preview.harness || harness }));
        showCliCopy(scope);
      } else {
        setOptimizeNotice(message);
      }
    } else {
      openOptimizeDialog(preview.applied);
    }
  } catch (err) {
    setOptimizeNotice(errorText(err));
  } finally {
    unlisten();
    optimizeRunning = false;
    setBusy(false);
    dom.optimizeApplyButton.textContent = t("optimize.apply");
    updateApplyState();
  }
}

async function onOptimizeDialogConfirm() {
  if (optimizeRunning || !currentPlan) {
    closeOptimizeDialog();
    return;
  }
  const items = buildApplyItems(currentPlan, Array.from(selectedPaths));
  optimizeRunning = true;
  setBusy(true);
  dom.optimizeApplyButton.disabled = true;
  dom.optimizeApplyButton.textContent = t("optimize.applying");
  closeOptimizeDialog();
  dom.progressPanel.hidden = false;
  let unlisten = () => {};
  try {
    unlisten = await listen(PROGRESS_EVENT, (event) => onProgressFrame(event.payload));
  } catch {
    // Progress is best-effort; the returned outcome is authoritative.
  }
  try {
    const harness = dom.harnessSelect.value;
    const outcome = await invoke("apply_optimize", {
      harness: harness || undefined,
      items,
      confirmed: true,
      dryRun: false,
    });
    if (outcome.alreadyRunning) {
      setOptimizeNotice(t("optimize.notice.busy"));
    } else if (outcome.ok) {
      lastApplyOutcome = outcome;
      renderOptimizeResult(outcome);
      setOptimizeNotice(null);
    } else {
      const message = outcome.error || t("error.unknown");
      if (isHeadlessRefusal(message)) {
        setOptimizeNotice(t("optimize.notice.headless", { harness: outcome.harness || harness }));
        showCliCopy(currentScope());
      } else {
        setOptimizeNotice(message);
      }
    }
  } catch (err) {
    setOptimizeNotice(errorText(err));
  } finally {
    unlisten();
    optimizeRunning = false;
    setBusy(false);
    dom.optimizeApplyButton.textContent = t("optimize.apply");
    updateApplyState();
  }
}

// --- cleanup screen (Slice 3b Task C) --------------------------------------
//
// Saved plans/backups list + explicit-only sweep. The rail導線 and [hidden]
// panel mirror the optimize screen; the listing shows newest first with
// sizes (the same order the sweep keeps in, the Task A pin), and deletion
// runs only from the sweep button — loading the list never deletes.
// Every backend string reaches the DOM through textContent.

// Empty input means the default (3); a bare non-negative integer passes
// through; anything else refuses (null) so the sweep never runs on a
// misread count. Pure and self-contained (no module constants, no t() /
// DOM / bridge) so the smoke pins it under Node. The default 3 matches the
// keep input's initial value in index.html.
function parseKeepInput(text) {
  if (text === null || text === undefined) return 3;
  const trimmed = String(text).trim();
  if (trimmed === "") return 3;
  if (!/^[0-9]+$/.test(trimmed)) return null;
  return Number(trimmed);
}

function setCleanupNotice(text) {
  dom.cleanupNotice.textContent = text === null || text === undefined ? "" : String(text);
  dom.cleanupNotice.hidden = text === null || text === undefined || text === "";
}

function showCleanup() {
  showingCleanup = true;
  showingOptimize = false;
  hideErrorPanel();
  dom.emptyPanel.hidden = true;
  dom.viewStage.hidden = true;
  dom.optimizePanel.hidden = true;
  dom.cleanupPanel.hidden = false;
  dom.cleanupResult.replaceChildren();
  dom.cleanupResult.hidden = true;
  for (const tab of dom.tabs.querySelectorAll("[data-view]")) {
    tab.classList.remove("is-active");
    tab.setAttribute("aria-selected", "false");
  }
  loadCleanup();
}

function renderCleanupArea(titleKey, entries) {
  const box = section(titleKey, []);
  if (entries.length === 0) {
    box.appendChild(tableNote(t("cleanup.empty")));
  } else {
    box.appendChild(dataTable(
      [
        { label: t("head.path"), wrap: true },
        { label: t("head.size"), numeric: true },
        { label: t("head.modified") },
      ],
      entries.map((entry) => [entry.path, entry.bytes, entry.modified]),
    ));
  }
  return box;
}

function renderCleanupPanel() {
  dom.cleanupPlans.replaceChildren();
  dom.cleanupBackups.replaceChildren();
  if (!lastCleanup) return;
  dom.cleanupPlans.appendChild(renderCleanupArea("cleanup.plans", lastCleanup.plans));
  dom.cleanupBackups.appendChild(renderCleanupArea("cleanup.backups", lastCleanup.backups));
  // Each backup generation restores through the rollback dialog (PBI 16):
  // preview first, real restore on confirm only.
  dom.cleanupBackups.appendChild(renderRollbackRows(lastCleanup.backups));
  updateRollbackButtons();
  if (lastCleanup.skipped > 0) {
    dom.cleanupBackups.appendChild(tableNote(t("cleanup.skipped") + ": " + lastCleanup.skipped));
  }
}

// Read-only: lists the saved plans and backup generations with their sizes.
// No guard, no progress — the same instant read as get_view — and never a
// deletion: the sweep lives only in onCleanupSweepClick below.
async function loadCleanup() {
  setCleanupNotice(null);
  try {
    const payload = await invoke("get_cleanup");
    lastCleanup = payload;
    dom.cleanupResult.replaceChildren();
    dom.cleanupResult.hidden = true;
    renderCleanupPanel();
  } catch (err) {
    setCleanupNotice(errorText(err));
  }
}

function renderCleanupResult(outcome) {
  dom.cleanupResult.replaceChildren();
  const box = section("cleanup.result", [
    cardRow([
      [t("cleanup.removed"), outcome.removed.length],
      [t("cleanup.kept"), outcome.keptPlans + outcome.keptBackups],
      [t("cleanup.skipped"), outcome.skipped.length],
    ]),
  ]);
  if (outcome.removed.length > 0) {
    box.appendChild(dataTable(
      [{ label: t("head.path"), wrap: true }],
      outcome.removed.map((path) => [path]),
    ));
    box.appendChild(tableNote(t("head.size") + ": " + fmtInt(outcome.removedBytes)));
  }
  dom.cleanupResult.appendChild(box);
  dom.cleanupResult.hidden = false;
}

// The one explicit deletion path: the button click snapshots the keep count
// and sweeps both areas down to the newest `keep` each. Cancel/close cannot
// reach this IPC — there is no dialog, only the button.
async function onCleanupSweepClick() {
  if (cleanupRunning || optimizeRunning) {
    setCleanupNotice(t("cleanup.notice.busy"));
    return;
  }
  const keep = parseKeepInput(dom.cleanupKeep.value);
  if (keep === null) {
    setCleanupNotice(t("cleanup.notice.keep"));
    return;
  }
  cleanupRunning = true;
  setBusy(true);
  dom.cleanupSweepButton.disabled = true;
  dom.cleanupSweepButton.textContent = t("cleanup.sweeping");
  setCleanupNotice(null);
  dom.progressPanel.hidden = false;
  let unlisten = () => {};
  try {
    unlisten = await listen(PROGRESS_EVENT, (event) => onProgressFrame(event.payload));
  } catch {
    // Progress is best-effort; the returned outcome is authoritative.
  }
  try {
    const outcome = await invoke("run_cleanup_keep", { keep });
    if (outcome.alreadyRunning) {
      setCleanupNotice(t("cleanup.notice.busy"));
    } else if (outcome.ok) {
      renderCleanupResult(outcome);
      await loadCleanup();
    } else {
      setCleanupNotice(outcome.error || t("error.unknown"));
    }
  } catch (err) {
    setCleanupNotice(errorText(err));
  } finally {
    unlisten();
    cleanupRunning = false;
    setBusy(false);
    dom.cleanupSweepButton.textContent = t("cleanup.sweep");
    updateApplyState();
  }
}

// --- rollback (PBI 16) ---------------------------------------------------------
//
// Backup-generation restore through the PBI-12 lib path: every row in the
// cleanup backups list carries a Restore button; the click previews
// (dry_run) into the inline dialog, confirm runs the real restore with the
// dialog's external-drift verdict, cancel never reaches the IPC. Frozen and
// the optimize slot gate the buttons (updateRollbackButtons, the same bit
// the sweep reads), the backend refuses at its own entry too. Every backend
// string reaches the DOM through textContent.

let rollbackRunning = false;
let pendingRollback = null;

// The restore buttons go inert while frozen or while any optimize/cleanup
// run holds the slot — the same doubling the sweep button already does
// (reads MetaPayload.frozen, backend refuses too).
function updateRollbackButtons() {
  if (!dom.cleanupBackups) return;
  const frozen = lastMeta !== null && lastMeta.frozen === true;
  const inert = frozen || cleanupRunning || optimizeRunning || rollbackRunning;
  for (const button of dom.cleanupBackups.querySelectorAll(".rollback-restore-button")) {
    button.disabled = inert;
  }
}

function renderRollbackRows(entries) {
  const frag = document.createDocumentFragment();
  for (const entry of entries) {
    const row = el("div", "field-row");
    row.appendChild(el("span", "mono", entry.path));
    const button = el("button", "root-button rollback-restore-button", t("cleanup.restore"));
    button.type = "button";
    button.addEventListener("click", () => onRollbackPreviewClick(entry.path));
    row.appendChild(button);
    frag.appendChild(row);
  }
  return frag;
}

function openRollbackDialog(pending) {
  dom.rollbackDialogPaths.replaceChildren();
  for (const path of pending.wouldRestore) {
    dom.rollbackDialogPaths.appendChild(el("li", null, path));
  }
  dom.rollbackDialogLead.textContent = t("cleanup.dialog.lead", { count: pending.wouldRestore.length });
  dom.rollbackDialogGeneration.textContent =
    t("optimize.generation") + ": " + pending.generation;
  dom.rollbackDialogExternal.checked = false;
  pendingRollback = pending;
  dom.rollbackDialogOverlay.hidden = false;
  // Initial focus lands on cancel: the destructive choice is never the
  // default tab stop on open.
  dom.rollbackDialogCancel.focus();
}

function closeRollbackDialog() {
  pendingRollback = null;
  dom.rollbackDialogOverlay.hidden = true;
}

function onRollbackDialogCancel() {
  // Cancel keeps the generation and changes nothing (the backend's Aborted
  // folds before any slot, write, or boundary): the wording and the code
  // agree.
  closeRollbackDialog();
  setCleanupNotice(t("cleanup.dialog.kept"));
}

// Preview runs the validated ladder: dry_run first (confirmed, no writes)
// to surface the would-restore list into the inline dialog, then the real
// restore on confirm only. Cancel never reaches the IPC.
async function onRollbackPreviewClick(generation) {
  if (rollbackRunning || cleanupRunning || optimizeRunning) {
    setCleanupNotice(t("cleanup.notice.busy"));
    return;
  }
  rollbackRunning = true;
  setBusy(true);
  updateRollbackButtons();
  setCleanupNotice(null);
  dom.progressPanel.hidden = false;
  let unlisten = () => {};
  try {
    unlisten = await listen(PROGRESS_EVENT, (event) => onProgressFrame(event.payload));
  } catch {
    // Progress is best-effort; the returned outcome is authoritative.
  }
  try {
    const harness = dom.harnessSelect.value;
    const preview = await invoke("rollback_optimize", {
      harness: harness || undefined,
      generation,
      confirmExternal: false,
      confirmed: true,
      dryRun: true,
    });
    if (preview.alreadyRunning) {
      setCleanupNotice(t("cleanup.notice.busy"));
    } else if (!preview.ok) {
      setCleanupNotice(preview.error || t("error.unknown"));
    } else {
      openRollbackDialog({ generation, wouldRestore: preview.restored });
    }
  } catch (err) {
    setCleanupNotice(errorText(err));
  } finally {
    unlisten();
    rollbackRunning = false;
    setBusy(false);
    updateRollbackButtons();
  }
}

async function onRollbackDialogConfirm() {
  if (!pendingRollback) {
    closeRollbackDialog();
    return;
  }
  const { generation } = pendingRollback;
  const confirmExternal = dom.rollbackDialogExternal.checked === true;
  closeRollbackDialog();
  rollbackRunning = true;
  setBusy(true);
  updateRollbackButtons();
  dom.progressPanel.hidden = false;
  let unlisten = () => {};
  try {
    unlisten = await listen(PROGRESS_EVENT, (event) => onProgressFrame(event.payload));
  } catch {
    // Progress is best-effort; the returned outcome is authoritative.
  }
  try {
    const harness = dom.harnessSelect.value;
    const outcome = await invoke("rollback_optimize", {
      harness: harness || undefined,
      generation,
      confirmExternal,
      confirmed: true,
      dryRun: false,
    });
    if (outcome.alreadyRunning) {
      setCleanupNotice(t("cleanup.notice.busy"));
    } else if (outcome.ok) {
      setCleanupNotice(
        t("cleanup.restored", { count: outcome.restored.length, generation: outcome.generation }),
      );
    } else {
      setCleanupNotice(outcome.error || t("error.unknown"));
    }
  } catch (err) {
    setCleanupNotice(errorText(err));
  } finally {
    unlisten();
    rollbackRunning = false;
    setBusy(false);
    updateRollbackButtons();
  }
}

// --- export (PBI 14) -----------------------------------------------------------
//
// Rail導線 into the redacted bundle download. The window only picks the
// destination through the native save dialog and passes it to the
// save_export_bundle IPC; the bundle value itself is the PBI-11 CLI
// builder's, so the two surfaces can never drift. Like the root picker,
// cancel (null) leaves every bit of state untouched.

// The last destination a bundle was saved to, re-rendered on a language
// switch; null paints the notice hidden.
let lastExportPath = null;

// The default bundle file name, mirroring the retired web snapshot naming
// (harness + date) with the JSON bundle suffix. Pure so the smoke pins it.
function exportBundleFileName(harness, date = new Date()) {
  const safe = String(harness || "claude").replace(/[^a-z0-9_-]/gi, "-");
  const y = date.getFullYear();
  const m = String(date.getMonth() + 1).padStart(2, "0");
  const d = String(date.getDate()).padStart(2, "0");
  return "saniwalens-" + safe + "-" + y + "-" + m + "-" + d + ".json";
}

// Route a backend export refusal into dictionary copy. The backend
// prefixes every export refusal with "save export: " (lib.rs); only the
// missing-store refusal has a notice — anything else (an unwritable
// destination, an I/O failure) shows verbatim through textContent, so the
// actual path stays visible. Pure so the smoke pins the routing.
function mapExportError(message) {
  const text = typeof message === "string" ? message : String(message);
  if (text.includes("no analyzed store for harness")) {
    return "export.noStore";
  }
  return null;
}

function setExportNotice(message) {
  if (!dom.exportNotice) return;
  dom.exportNotice.textContent = message === null || message === undefined ? "" : String(message);
  dom.exportNotice.hidden = message === null || message === undefined || message === "";
}

function renderExportNotice() {
  if (lastExportPath === null) {
    setExportNotice(null);
  } else {
    setExportNotice(t("export.saved", { path: lastExportPath }));
  }
}

// The save dialog: the dialog plugin's `save` through the window bridge,
// falling back to the same plugin command by name (both covered by the one
// dialog:allow-save grant). Cancel resolves to null and leaves every bit of
// export state untouched.
async function openExportSaveDialog() {
  const options = {
    defaultPath: exportBundleFileName(lastMeta && lastMeta.harness),
    filters: [{ name: "JSON", extensions: ["json"] }],
  };
  const dialog = bridge.dialog;
  if (dialog && typeof dialog.save === "function") {
    return dialog.save(options);
  }
  return invoke("plugin:dialog|save", { options });
}

// The one export path: without an analyzed store there is nothing to share,
// so the button guides to Analyze; otherwise the picked destination rides
// save_export_bundle and the notice names where the bundle landed.
async function onExportClick() {
  if (!lastMeta || !lastMeta.storeExists) {
    showErrorPanel(t("export.noStore"));
    return;
  }
  let selection;
  try {
    selection = await openExportSaveDialog();
  } catch (err) {
    showErrorPanel(errorText(err));
    return;
  }
  // Cancel (null) is not a choice: state stays exactly as it was.
  const picked = coerceDialogSelection(selection);
  if (picked === null) return;
  hideErrorPanel();
  setExportNotice(null);
  try {
    const outcome = await invoke("save_export_bundle", {
      harness: (lastMeta && lastMeta.harness) || undefined,
      path: picked,
    });
    lastExportPath = outcome.path;
    renderExportNotice();
  } catch (err) {
    const message = err && err.message !== undefined ? err.message : String(err);
    const key = mapExportError(message);
    showErrorPanel(key ? t(key) : message || t("export.saveFailed"));
  }
}

// --- actions ------------------------------------------------------------------

async function onAnalyzeClick() {
  if (analyzeRunning) return;
  analyzeRunning = true;
  setBusy(true);
  dom.analyzeButton.disabled = true;
  dom.analyzeButton.textContent = t("rail.analyzing");
  dom.progressPanel.hidden = false;
  dom.progressLog.replaceChildren();
  // Subscribe before invoking so the earliest frames cannot be missed; the
  // backend emits stage frames plus one terminal done/failed frame.
  let unlisten = () => {};
  try {
  // Tauri delivers an Event envelope ({event, id, payload}); the frame the
  // backend emits is the payload. Passing the envelope straight through
  // rendered every stage as "undefined".
  unlisten = await listen(PROGRESS_EVENT, (event) => onProgressFrame(event.payload));
  } catch {
    // Progress is best-effort; the returned outcome is authoritative.
  }
  try {
    const harness = dom.harnessSelect.value;
    // null stays the default: undefined serializes the arg away, so the
    // backend resolves recorded-or-default exactly like the arg-less call
    // the window made before Slice 3a.
    const outcome = await invoke("run_analyze", {
      harness: harness || undefined,
      projectsRoot: pickedRoot === null ? undefined : pickedRoot,
    });
    if (outcome.ok) {
      committedRoot = pickedRoot;
      if (outcome.stats) appendProgressSummary(outcome.stats);
      renderRoot();
      await refreshMeta();
      await loadScopeOptions();
      await loadCurrentView();
    } else if (outcome.alreadyRunning) {
      onProgressFrame({ stage: "busy" });
    } else {
      const mapped = mapRootError(outcome.error || "");
      if (mapped) {
        // The backend refused the override (empty / missing / not a
        // directory): fall back to the last root that analyzed cleanly and
        // say so in the window language, never in the backend's English.
        pickedRoot = committedRoot;
        renderRoot();
        const notice = mapped.path === null ? t(mapped.key) : t(mapped.key, { path: mapped.path });
        onProgressFrame({ stage: "failed", message: notice });
        showErrorPanel(notice);
      } else {
        // A downstream refusal (for example the CLI's "no opencode database
        // at ..." under an override): the picked root stands — the folder
        // may just need its database — and the backend wording rides the
        // existing notice path through textContent.
        onProgressFrame({ stage: "failed", message: outcome.error || "" });
        showErrorPanel(outcome.error || "");
      }
    }
  } catch (err) {
    showErrorPanel(errorText(err));
  } finally {
    unlisten();
    analyzeRunning = false;
    setBusy(false);
    dom.analyzeButton.disabled = false;
    dom.analyzeButton.textContent = t("rail.analyze");
  }
}

async function refreshMeta() {
  try {
    lastMeta = await invoke("get_meta");
    renderStoreStatus();
    updateApplyState();
  } catch {
    // The view already refreshed its own counts; meta is supplementary here.
  }
}

async function onRevealClick() {
  if (!lastMeta) return;
  try {
    await invoke("reveal_store", { path: lastMeta.storePath });
  } catch (err) {
    showErrorPanel(errorText(err));
  }
}

// --- boot ------------------------------------------------------------------

function bindEvents() {
  dom.tabs.addEventListener("click", (event) => {
    const button = event.target.closest("[data-view]");
    if (!button) return;
    const view = button.dataset.view;
    if (!VIEWS.includes(view)) return;
    if (showingOptimize || showingCleanup) {
      // Leaving the optimize or cleanup panel through a tab: the rail導線 is
      // modal to the stage, so any tab returns to the live view (even
      // re-clicking the already-active one, which the early return below
      // would swallow).
      showingOptimize = false;
      showingCleanup = false;
      dom.optimizePanel.hidden = true;
      dom.cleanupPanel.hidden = true;
      dom.viewStage.hidden = false;
    } else if (view === activeView) {
      return;
    }
    activeView = view;
    for (const tab of dom.tabs.querySelectorAll("[data-view]")) {
      const selected = tab.dataset.view === activeView;
      tab.classList.toggle("is-active", selected);
      tab.setAttribute("aria-selected", selected ? "true" : "false");
    }
    loadCurrentView();
  });
  for (const button of dom.langButtons) {
    button.addEventListener("click", () => {
      if (button.dataset.lang === lang) return;
      setLang(button.dataset.lang);
      if (showingOptimize) {
        renderOptimizePanel();
        if (lastApplyOutcome) renderOptimizeResult(lastApplyOutcome);
      }
      if (showingCleanup) {
        renderCleanupPanel();
      }
      loadCurrentView();
    });
  }
  dom.analyzeButton.addEventListener("click", onAnalyzeClick);
  dom.optimizeOpenButton.addEventListener("click", showOptimize);
  dom.cleanupOpenButton.addEventListener("click", showCleanup);
  dom.cleanupBackButton.addEventListener("click", returnToViews);
  dom.cleanupRefreshButton.addEventListener("click", loadCleanup);
  dom.cleanupSweepButton.addEventListener("click", onCleanupSweepClick);
  dom.exportOpenButton.addEventListener("click", onExportClick);
  dom.optimizeBackButton.addEventListener("click", returnToViews);
  dom.optimizePlanButton.addEventListener("click", onOptimizePlanClick);
  dom.optimizeApplyButton.addEventListener("click", onOptimizeApplyClick);
  dom.optimizeCopyCliButton.addEventListener("click", onOptimizeCopyCliClick);
  dom.optimizeDialogCancel.addEventListener("click", onOptimizeDialogCancel);
  dom.optimizeDialogConfirm.addEventListener("click", onOptimizeDialogConfirm);
  dom.rollbackDialogCancel.addEventListener("click", onRollbackDialogCancel);
  dom.rollbackDialogConfirm.addEventListener("click", onRollbackDialogConfirm);
  dom.optimizeDialogOverlay.addEventListener("keydown", (event) => {
    // The inline dialog cancels on Escape like a native one; focus is
    // already on cancel, so Enter there takes the same path.
    if (event.key === "Escape") {
      event.preventDefault();
      onOptimizeDialogCancel();
    }
  });
  dom.rollbackDialogOverlay.addEventListener("keydown", (event) => {
    // The inline dialog cancels on Escape like a native one; focus is
    // already on cancel, so Enter there takes the same path.
    if (event.key === "Escape") {
      event.preventDefault();
      onRollbackDialogCancel();
    }
  });
  dom.rootPickButton.addEventListener("click", onPickRootClick);
  dom.rootResetButton.addEventListener("click", onResetRootClick);
  dom.revealButton.addEventListener("click", onRevealClick);
  dom.harnessSelect.addEventListener("change", async () => {
    await loadScopeOptions();
    loadCurrentView();
  });
  dom.scopeInput.addEventListener("change", loadCurrentView);
  // One commit path for the rail text inputs (tiny-fix g4): "change" alone
  // reloads. Enter only blurs so the pending edit commits through "change"
  // once, instead of firing a second load beside it. The view race guard
  // (viewSeq) stays the arbiter when frames overlap. The scope picker is a
  // <select>, so it only needs "change".
  for (const input of [dom.windowLast, dom.windowSince, dom.windowUntil]) {
    input.addEventListener("change", loadCurrentView);
    input.addEventListener("keydown", (event) => {
      if (event.key === "Enter") {
        event.preventDefault();
        event.target.blur();
      }
    });
  }
}

async function boot() {
  dom.versionBadge = byId("version-badge");
  dom.harnessSelect = byId("harness-select");
  dom.windowLast = byId("window-last");
  dom.windowSince = byId("window-since");
  dom.windowUntil = byId("window-until");
  dom.scopeInput = byId("scope-input");
  dom.langButtons = Array.from(document.querySelectorAll(".lang-button"));
  dom.analyzeButton = byId("analyze-button");
  dom.rootPickButton = byId("root-pick-button");
  dom.rootResetButton = byId("root-reset-button");
  dom.rootPath = byId("root-path");
  dom.rootDropzone = byId("root-dropzone");
  dom.rootRerunHint = byId("root-rerun-hint");
  dom.progressPanel = byId("progress-panel");
  dom.progressSpinner = byId("progress-spinner");
  dom.progressElapsed = byId("progress-elapsed");
  dom.progressLog = byId("progress-log");
  dom.optimizeProgress = byId("optimize-progress");
  dom.optimizeProgressLog = byId("optimize-progress-log");
  dom.optimizeSpinner = byId("optimize-spinner");
  dom.optimizeElapsed = byId("optimize-elapsed");
  dom.storePath = byId("store-path");
  dom.revealButton = byId("reveal-button");
  dom.storeAnalyzedAt = byId("store-analyzed-at");
  dom.storeSessions = byId("store-sessions");
  dom.storeProjects = byId("store-projects");
  dom.tabs = byId("tabs");
  dom.optimizePanel = byId("optimize-panel");
  dom.optimizeOpenButton = byId("optimize-open-button");
  dom.optimizeDirectives = byId("optimize-directives");
  dom.optimizeTimeout = byId("optimize-timeout");
  dom.optimizePlanButton = byId("optimize-plan-button");
  dom.optimizeBackButton = byId("optimize-back-button");
  dom.optimizeNotice = byId("optimize-notice");
  dom.optimizeBriefing = byId("optimize-briefing");
  dom.optimizePreview = byId("optimize-preview");
  dom.optimizeApplyButton = byId("optimize-apply-button");
  dom.optimizeCopyCliButton = byId("optimize-copy-cli-button");
  dom.optimizeCliCommand = byId("optimize-cli-command");
  dom.optimizeResult = byId("optimize-result");
  dom.optimizeDialogOverlay = byId("optimize-dialog-overlay");
  dom.optimizeDialogLead = byId("optimize-dialog-lead");
  dom.optimizeDialogPaths = byId("optimize-dialog-paths");
  dom.optimizeDialogGeneration = byId("optimize-dialog-generation");
  dom.optimizeDialogCancel = byId("optimize-dialog-cancel");
  dom.optimizeDialogConfirm = byId("optimize-dialog-confirm");
  dom.rollbackDialogOverlay = byId("rollback-dialog-overlay");
  dom.rollbackDialogLead = byId("rollback-dialog-lead");
  dom.rollbackDialogPaths = byId("rollback-dialog-paths");
  dom.rollbackDialogGeneration = byId("rollback-dialog-generation");
  dom.rollbackDialogExternal = byId("rollback-dialog-external");
  dom.rollbackDialogCancel = byId("rollback-dialog-cancel");
  dom.rollbackDialogConfirm = byId("rollback-dialog-confirm");
  dom.cleanupOpenButton = byId("cleanup-open-button");
  dom.cleanupPanel = byId("cleanup-panel");
  dom.cleanupBackButton = byId("cleanup-back-button");
  dom.cleanupKeep = byId("cleanup-keep");
  dom.cleanupRefreshButton = byId("cleanup-refresh-button");
  dom.cleanupSweepButton = byId("cleanup-sweep-button");
  dom.cleanupNotice = byId("cleanup-notice");
  dom.cleanupPlans = byId("cleanup-plans");
  dom.cleanupBackups = byId("cleanup-backups");
  dom.cleanupResult = byId("cleanup-result");
  dom.exportOpenButton = byId("export-open-button");
  dom.exportNotice = byId("export-notice");
  dom.errorPanel = byId("error-panel");
  dom.errorMessage = byId("error-message");
  dom.emptyPanel = byId("empty-panel");
  dom.emptyTitle = byId("empty-title");
  dom.emptyHint = byId("empty-hint");
  dom.viewStage = byId("view-stage");

  if (!invoke || !listen) {
    applyStaticI18n();
    showErrorPanel(t("error.noBridge"));
    return;
  }
  assertDictionaryParity();
  bindEvents();
  subscribeRootDrop();
  renderRoot();
  try {
    lastMeta = await invoke("get_meta");
    initHarnessSelect(lastMeta);
    setLang(lastMeta.language === "ja" ? "ja" : "en");
  } catch (err) {
    applyStaticI18n();
    showErrorPanel(errorText(err));
  }
  // Non-fatal: the badge stays hidden when the stamp is unreadable.
  try {
    const version = await invoke("get_app_version");
    if (version) {
      dom.versionBadge.textContent = version;
      dom.versionBadge.hidden = false;
    }
  } catch {
    // leave the badge hidden
  }
  await loadScopeOptions();
  loadCurrentView();
}

boot();
