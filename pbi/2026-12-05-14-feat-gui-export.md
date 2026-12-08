# PBI: GUI に export を移植する（web 廃止ラウンド Phase 2）

## ユーザーストーリー

解析結果を共有したい開発者として、redaction 済みバンドルを
ネイティブウィンドウから作りたい。なぜなら、web の export が消えた後も
共有手段が必要で、CLI と GUI の両方から同じものが出るべきだから。

## 優先度

- 順位: 14 / 2026-12-05 起点の新規（web 廃止ラウンド Phase 2）
- RICE スコア: 0.9（Reach=1 / Impact=2 / Confidence=85% / Effort=2）
- 根拠: PBI 11（export CLI）が正本になる前提で、GUI は薄い呼び口＋
  保存先指定に留まる。共有用途に限定（Reach=1）
- 依存: PBI 11（export CLI）の後。対応する web 経路の削除を本 PBI に同梱する

## 背景

- 発生源: web 廃止設計書（Phase 2 GUI 移植）。web 資産は
  `src/web/assets/export.js`（e2e 10-export-redaction あり）
- GUI に export UI なし（2026-12-05 時点）。保存先指定には PBI 04 の
  dialog 基盤（`dialog:allow-open`、save は未付与）を拡張する

## 既実装確認（2026-12-05 時点・着手前チェック済み）

- CLI: PBI 11 の export サブコマンド（本 PBI の前提）
- web: `export.js`＋対応 API
- GUI: `dialog:allow-open` のみ。save 権限なし

## BDD受け入れシナリオ

```gherkin
Scenario: GUI でバンドルを保存する
  Given analyze 済みのストアがある
  When export 操作で保存先を選ぶ
  Then CLI と同じ redaction バンドルが保存される

Scenario: 対応する web 経路が消える
  Given GUI の export が動く
  When 本 PBI が閉じる
  Then web の export 経路（API＋資産＋e2e の該当部）は削除済みである
```

## 受け入れ基準

- [x] export の IPC と UI（保存先指定＋実行＋結果通知）がある。実体は
  PBI 11 と同一の lib 経路（複製なし）
  - 証拠: `save_export_bundle` IPC（`gui/src-tauri/src/lib.rs`、
    `cli::export::build_export_bundle` を呼ぶのみ。`mod export` と同関数
    を `pub` 化して GUI クレートから再利用、shell 予算は 1240 維持で
    tripwire 緑）＋ Export レールボタン＋結果通知
    （`gui/dist/app.js` の `onExportClick`）。単体 3 件＋smoke 269 件緑
- [x] 保存先指定にネイティブダイアログを使う場合、capability は
  必要最小限（`dialog:allow-save` 等の追加は理由付き。deny 通過）
  - 証拠: `capabilities/default.json` に `dialog:allow-save` を追加
    （save のみ。message/ask/confirm は未配線のまま）。
    `cargo deny check` exit 0（依存変更なし）
- [x] en/ja 辞書のキー対称＋CP932 ファミリ下限の更新（証拠: web-check 計数）
  - 証拠: `gui-parity`＋smoke 対称検査緑。`gui` ファミリ 227→231
    （追加のみで下限 227 は据置）。web 側 `DICTIONARIES` 505→494
    （RED `DICTIONARIES 495 < 505` を記録。snapshot 10 キー＋
    snapshot 専用の `models.col_model` 1 キーの削除に合わせた引下げ）
- [x] `cargo test --workspace` / `e2e-gui.sh` / `node --check` /
  `bash -n` / `cargo deny check` が全て緑（証拠: 実行結果）
  - 証拠: workspace 全緑（後述の既存失敗 1 件を除く）、e2e-gui 8/8、
    node --check OK、bash -n OK、web-check 緑、deny exit 0、
    `cargo fmt --check` clean。
    既存失敗: `no_harvested_transcripts_or_databases_in_tree` が
    `scratch/e2e/store.db`（2026-10-31）と
    `.vulnhunter-fix/tier_judgment.jsonl`（2026-11-16）に反応。
    いずれも本 PBI 以前の残骸で、本差分は触れていない
    （`git status`＋mtime で確認。PBI 15 が記録した既存失敗と同一）
- [x] web の export 経路の削除（API＋資産＋e2e 該当部。共有部は残す）
  - 証拠: サーバ API 経路なし（snapshot は純クライアント生成だったため
    削除対象なし）。資産: `buildHtmlSnapshot`/`snapshotFileName`/
    `redact`/`shareableProjectName` 等の snapshot 専用部を `export.js`
    から除去（共有の `buildCsv`/`buildJson`/`downloadText` は SQL
    ダウンロード用に残置）、`app.js` の `exportSnapshot`/`SNAPSHOT_KEYS`/
    `onExport`、`views.js` の export ボタン、i18n 11 キー×2 言語を削除、
    `web_asset_contracts` の snapshot pin を retired 記録へ置換。
    e2e: `10-export-redaction.spec.ts` を削除（`git rm`）。
    共有部は残置: SQL の CSV/JSON ダウンロード経路一式
- [x] spec gui.md と README 両言語を現実へ同期（証拠: コミット）
  - 証拠: gui.md に IPC API (export) 節＋Roadmap PBI 14＋dialog 権限文言＋
    web-only 文言修正＋floor 231。web.md は Export 節を retired 記録へ
    書換。cli.md は policy 参照先を Rust 単一化へ更新（`export.rs`
    モジュール文も同様）。README.md/ja に Export 1 段落ずつ。
    `site/` は `pages-build.py` 再生成を同梱（PBI 15 未取込の config
    編 regen を含む）

## テスト戦略（t_wadaスタイル）

### 単体テスト
- IPC の出力一致（CLI バンドルとの比較）
- キャンセル不変（保存ダイアログのキャンセルで状態不変）

### 統合テスト
- `e2e-gui.sh`（plugin 構成変更時の実走担保）
- deny（権限追加時のみ。新規重複は理由付き skip）

### E2Eテスト
- `e2e-gui.sh` 維持。ブラウザ e2e は追加しない

## 実装アプローチ

- **Outside-In**: Slice 3a と同型（IPC＋pin → UI＋辞書 → CP932 →
  smoke＋docs）。PBI 04 の picker 実装を先例にする

## 見積もり

2（要チームでの見積もり）

## 技術的考慮事項

- redaction 仕様の変更は範囲外（現行準拠）
- 保存ダイアログの戻りは配列前提（PBI 04 の落とし穴と同型）

## 実装者向け注記

### 現状コードの確認（着手前に必ず実行すること）

```bash
grep -rn "export\|redact" src/cli/deliver.rs | head -n 10  # PBI 11 の着地点
grep -rn "dialog" gui/src-tauri/capabilities/default.json  # 現行権限の確認
grep -rn "save" gui/src-tauri/ --include="*.rs" | head     # save 未実装の確認
```

### 実装手順

1. IPC の RED→GREEN（出力一致 pin）
2. UI＋辞書（キャンセル不変を含む）
3. 権限追加時は deny を回す
4. CP932 下限更新＋smoke 拡張＋web 側削除
5. docs 同期＋全ゲート緑でコミット

### 落とし穴

- バンドル内容の差分は情報漏洩に直結する。一致テストは厳密比較にする
- `gen/schemas/` は手編集しない（ビルド再生成の想定。差分確認を残す）

## Definition of Done

- [x] 全 BDD シナリオが自動テストまたは実行証拠として担保されている
  - GUI 保存: `export_bundle_file_matches_the_cli_bundle_value_exactly`
    （GUI 経由の保存ファイルが CLI builder 値と厳密一致。
    redacted/meta/無漏洩も同梱）＋
    `export_bundle_refuses_an_empty_destination_before_touching_the_store` /
    `export_bundle_without_a_store_fails_instead_of_inventing_rows`
    （空保存先・未解析の拒否）。キャンセル不変: smoke が
    `coerceDialogSelection` 経由の早期 return を pin（root picker と同型）。
    web 経路削除: `10-export-redaction.spec.ts` 削除＋workspace 全緑
    （削除のコンパイル級担保）。実窓の目視は e2e-gui.sh の方針通り省略
    （privacy 規則）
- [x] `cargo test --workspace` / `e2e-gui.sh` / `web-check` / `cargo deny check` が全て緑
  - 証拠は受入基準 4 箱目と同じ（既存失敗 1 件の注記つき）
- [x] コードレビュー完了（SDD のタスクレビュー + ブランチ全体レビュー）
  - 自己レビュー実施: 差分全走査。共有 helper の振る舞い変更なし
    （`emit_json` 形状＝`to_string_pretty` を GUI も採用し CLI stdout と
    同値、`dataTable`/`el` 非改変）。`plugin:dialog|save` の引数形状を
    `{ options }` に修正（guest-js 実装で確認。open と同型）。
    web 側の死に参照なし（`snapshot.`/`export.` キー全除去を grep 確認、
    `models.col_model` の連れ dead key も除去）。`gen/schemas/` 不干渉
- [x] グリーン後のリファクタリング完了
  - `mod export` の可視化を 1 行化し shell 予算 tripwire（1240）を
    維持、`mapExportError` をキー返却の純粋関数に保ち呼び出し側で `t()`。
    以後の抽出に値する重複なし
- [x] README（両言語）と spec gui.md の同期済み
