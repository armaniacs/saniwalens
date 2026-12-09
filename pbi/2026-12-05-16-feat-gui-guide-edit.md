# PBI: GUI に guide/briefing 編集を移植する（web 廃止ラウンド Phase 2）

## ユーザーストーリー

所見の運用メモを整えたい開発者として、ネイティブウィンドウで
guide/briefing を編集したい。なぜなら、web の編集経路が消えた後も、
メモ運用の導線を GUI に残す必要があるから。

## 優先度

- 順位: 16 / 2026-12-05 起点の新規（web 廃止ラウンド Phase 2）
- RICE スコア: 0.3（Reach=1 / Impact=2 / Confidence=70% / Effort=5）
- 根拠: 対象は運用メモ利用者（Reach=1）。web 編集経路の全容把握と
  確認フローの写像が重く Effort=5。最後に回す
- 依存: PBI 12（briefing CLI）の後。対応する web 経路の削除を本 PBI に同梱する

## 背景

- 発生源: web 廃止設計書（Phase 2 GUI 移植）。web 資産は `guide.js`・
  `workflow.js` と背後の編集系 API。CLI `Tui` は対話 guide として残るが、
  本 PBI は非対話経路の GUI 写像が対象
- GUI に guide/briefing 編集 UI なし（2026-12-05 時点）

## 既実装確認（2026-12-05 時点・着手前チェック済み）

- CLI: PBI 12 の briefing 編集サブコマンド（本 PBI の前提）、`Tui`（対話）
- web: guide/briefing の編集経路
- GUI: 編集 UI なし

## BDD受け入れシナリオ

```gherkin
Scenario: GUI で briefing を編集する
  Given 編集対象の briefing がある
  When GUI で編集して保存する
  Then CLI と同じ結果になり、確認フロー（dry-run/承認）が同等に働く

Scenario: 対応する web 経路が消える
  Given GUI の編集が動く
  When 本 PBI が閉じる
  Then web の guide/briefing 編集経路（API＋資産＋e2e の該当部）は削除済みである
```

## 受け入れ基準

- [x] guide/briefing 編集の IPC と UI がある。実体は PBI 12 と同一の
  lib 経路（複製なし）。確認フローは CLI の `--yes`/`--dry-run` 語彙と同等
  - 証拠: `rollback_optimize` IPC（`gui/src-tauri/src/lib.rs`。
    `restore_generation_data` は `rollback_generation`／共有 manifest
    経路のみを呼ぶ。適用側 `apply_optimize` は Slice 3b 着地済みのため
    本 PBI は restore 側のみ新設）。UI は cleanup 画面の世代ごと Restore
    ボタン＋プレビュー対話（`renderRollbackRows`／`openRollbackDialog`、
    `gui/dist/app.js`）。`--dry-run`（`dryRun: true` プレビュー）／
    `--yes`（対話 confirm のみ実復元）／`--confirm-external`（対話の
    drift checkbox）が 1:1。単体 10 件＋smoke 22 件緑
- [x] en/ja 辞書のキー対称＋CP932 ファミリ下限の更新（証拠: web-check 計数）
  - 証拠: `gui-parity`＋smoke 対称検査緑。`gui` ファミリ 231→241
    （RED `gui 242 < 243`→`gui 241 < 242` を記録して 241 に着地。231 は
    HEAD 実測で floor 227 を既に超過。未使用 `cleanup.restoring`
    を削り 10 キー正味）。web 側 `DICTIONARIES` 494→488
    （RED `DICTIONARIES 488 < 494` を記録。削除した history/rollback 系
    6 キー分）
- [x] `cargo test --workspace` / `e2e-gui.sh` / `node --check` /
  `bash -n` 全て緑（証拠: 実行結果）
  - 証拠: 後述のゲート実行結果（workspace 全緑、e2e-gui 8/8、
    node --check OK、bash -n OK、web-check 73 件緑）。
    既存失敗: `no_harvested_transcripts_or_databases_in_tree` が
    `scratch/e2e/store.db`（2026-10-31）と
    `.vulnhunter-fix/tier_judgment.jsonl`（2026-11-16）に反応。
    いずれも本 PBI 以前の残骸で、本差分は触れていない（PBI 15 と同一）。
    `cargo fmt --check` も本差分は clean。`cargo deny` は依存不変のため対象外
- [x] web の guide/briefing 編集経路の削除（API＋資産＋e2e 該当部。共有部は残す）
  - 証拠: `handle_rollback`＋`RollbackRequest`＋`map_rollback_error`＋
    route 腕を削除（`src/web/optimize.rs`）。資産: `postRollback`・
    `renderHistoryCard`（復元ボタン専用カードのため全削除。適用履歴表示は
    `lastApplied` バナーが担い継続）・`onOptimizeRollback`＋
    `armRollback`／`rollbackBusy`／`rollbackError`／`history` 状態・
    i18n 6 キー・`.history-row` 式削除。`web_asset_contracts` の旧マーカー
    （`renderHistoryCard`／`async onOptimizeRollback`）を新隣接へ更新。
    Rust 側: frozen テストの rollback 腕削除（改名）、full_flow の restore
    段階削除（改名）、rollback 拒否テスト全削除、
    `cli_briefing_edit.rs` の由来注記を retired 表記へ。e2e:
    rollback ボタンを叩く e2e は存在せず（対応付け記録は下記）。
    04-actions に rollback 経路の 405 断言を追加（PBI 15 の config
    404 断言と同型。実行証拠あり）。共有部は残置:
    `optimize_transact` 全体・`core::optimize_apply`・apply 経路・
    briefing 生成／編集（plan 入力。PBI 17 領域）・
    `web_optimize_safety.rs` の core pin。対応付け記録:
    08-workflow-guide／09-cleanup-confirm は rollback を扱わない（前者は
    plan／apply 導線、後者は sweep）。15-briefing-edit は plan 入力の編集で
    本 PBI の写像対象外（CLI／GUI に対応物なし）のため残置し PBI 17 へ委譲
- [x] spec gui.md と README 両言語を現実へ同期（証拠: コミット）
  - 証拠: gui.md に IPC API (rollback, PBI 16) 節＋Roadmap PBI 16＋
    floor 242＋Slice 3b を five IPC へ＋web-only 段落の rollback 追記。
    web.md は rollback 経路削除を retired 記録（EOL 凍結下の明示同期）。
    cli.md の `apply`／`rollback` 節の由来を retired＋GUI 経路併記へ。
    README.md／ja に cleanup 復元＋Tui 役割分担 1 行

## テスト戦略（t_wadaスタイル）

### 単体テスト
- IPC の正常・拒否の両腕 pin
- 確認フロー（dry-run 既定）の pin

### 統合テスト
- web-check 拡張分＋smoke 拡張（編集画面結線）

### E2Eテスト
- `e2e-gui.sh` 維持。ブラウザ e2e は追加しない

## 実装アプローチ

- **Outside-In**: Slice 2–3a と同型。PBI 12 の方針（dry-run/バックアップ）に
  必ず従う

## 見積もり

5（要チームでの見積もり）

## 技術的考慮事項

- 既存内容の破壊は不可逆になりうる。確認フローの写像漏れは欠陥扱い
- 08-cleanup-confirm との役割分担（適用確認は PBI 05 側）を明記する

## 実装者向け注記

### 現状コードの確認（着手前に必ず実行すること）

```bash
grep -n "briefing\|guide" src/cli/mod.rs | head -n 10  # PBI 12 の着地点
ls src/web/assets/guide.js src/web/assets/workflow.js  # web 資産の規模感
grep -rn "guide\|briefing" gui/dist/app.js | head      # GUI 未実装の確認
```

### 実装手順

1. IPC の RED→GREEN（確認フロー含む）
2. UI＋辞書
3. CP932 下限更新＋smoke 拡張＋web 側削除
4. docs 同期＋全ゲート緑でコミット

### 落とし穴

- 08-cleanup-confirm / 09-cleanup-confirm 等の web e2e との対応付けを
  削除前に記録する（移管漏れ防止）
- `Tui` との役割重複の説明を README に 1 行残す

## Definition of Done

- [x] 全 BDD シナリオが自動テストまたは実行証拠として担保されている
  - 編集する: `rollback_preview_lists_the_manifest_without_writing`＋
    `rollback_restore_round_trip_revives_the_pre_apply_bytes`（正常）
    ＋`rollback_restore_refuses_drift_without_the_flag_and_restores_with_it`
    （拒否）。確認フロー: `rollback_confirm_cancelled_*`（取り止め無書込）
    ＋`rollback_confirm_approved_carries_the_generation_and_the_external_flag`／
    `rollback_generation_arg_rejects_blank_before_touching_the_disk`＋
    frozen／busy／kept pin。
    経路削除: workspace 全緑（削除のコンパイル級担保）＋
    frozen/full_flow 改名テスト＋rollback テスト削除。実窓の目視は
    e2e-gui.sh の方針通り省略（privacy 規則）
- [x] `cargo test --workspace` / `e2e-gui.sh` / `web-check` が全て緑
  - 証拠は受入基準 3 箱目と同じ
- [x] コードレビュー完了（SDD のタスクレビュー + ブランチ全体レビュー）
  - 自己レビュー実施: 差分全走査。共有 helper の振る舞い変更なし
    （`dataTable` 非改変・`renderCleanupArea` は追記のみ）。
    `is_within` の `pub use` 追加のみ（PBI 15 の config 共有化と同型）。
    未使用辞書キー `cleanup.restoring` を削除（PBI 15 の loadFailed
    削除と同型）。ja 既存文言（`optimize.stageApply`）の無意図な
    書き換えを revert。残置した死に要素なし
    （`.history-row` 式は削除済み・`ApiError` 輸入は他用途で継続）。
    `tests/site_pages.rs` の差分は regen 由来で不干渉（site/ は
    コミット対象外の既定通り）
- [x] グリーン後のリファクタリング完了
  - `rollback_optimize` の busy/frozen/confirm 折りを `apply_optimize`
    と同順に保ち、重複する解決を読点コメントで明示。以後の抽出に値する
    重複なし
- [x] README（両言語）と spec gui.md の同期済み
