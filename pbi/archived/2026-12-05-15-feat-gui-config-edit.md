# PBI: GUI に config 編集を移植する（web 廃止ラウンド Phase 2）

## ユーザーストーリー

設定を直したい開発者として、ネイティブウィンドウで config を
読み書きしたい。なぜなら、web の config 編集が消えた後も、
GUI を第一表面にするなら設定変更の導線が必要だから。

## 優先度

- 順位: 15 / 2026-12-05 起点の新規（web 廃止ラウンド Phase 2）
- RICE スコア: 1.1（Reach=2 / Impact=2 / Confidence=80% / Effort=3）
- 根拠: PBI 10（config CLI）が正本になる前提。設定変更は全利用者の
  関心事（Reach=2）
- 依存: PBI 10（config CLI）の後。対応する web 経路の削除を本 PBI に同梱する

## 背景

- 発生源: web 廃止設計書（Phase 2 GUI 移植）。web 経路は
  `GET /api/config`・`POST /api/config`（api.rs:1113-1210）
- GUI に config 編集 UI なし（2026-12-05 時点）

## 既実装確認（2026-12-05 時点・着手前チェック済み）

- CLI: PBI 10 の config 読書サブコマンド（本 PBI の前提）
- web: `/api/config` 読取・書込＋検証
- GUI: config UI なし

## BDD受け入れシナリオ

```gherkin
Scenario: GUI で config を読む
  Given 有効な config.toml がある
  When config 画面を開く
  Then 現在内容が表示される

Scenario: GUI で config を書く
  Given config 画面がある
  When 不正な内容で保存する
  Then CLI と同じ検証で拒否され、理由が分かる言語で通知される
  And 正常な内容では永続化される

Scenario: 対応する web 経路が消える
  Given GUI の config 編集が動く
  When 本 PBI が閉じる
  Then web の config 経路（API＋資産＋e2e の該当部）は削除済みである
```

## 受け入れ基準

- [x] config 読書の IPC と UI（表示＋編集＋保存＋検証通知）がある。
  実体は PBI 10 と同一の lib 経路（複製なし）
  - 証拠: `get_config`/`save_config` IPC（`gui/src-tauri/src/lib.rs`、
    `read_config_data`/`apply_config_update`/`validate_config_update` を
    呼ぶのみ）＋ Config タブ＋`renderConfigPanel`（`gui/dist/app.js`）。
    `ConfigUpdate`/`ConfigUpdateError`/`validate_`/`apply_`/`read_config_data`
    を `pub` 化して GUI クレートから再利用。単体 6 件＋smoke 249 件緑
- [x] 検証拒否が CLI と同一文言経路で通知される（en/ja 辞書キー化）
  - 証拠: `build_config_update` が共有 `Display` を
    `format_gui_error("save config", …)` で包む（`unknown harness 'borg'
    (claude | opencode | kilocode)` 等を pin）。窓側 `mapConfigError` が
    `config.error.*` 辞書キーへ分類し、通知に留めてフォームと draft を
    維持。smoke で 6 腕を実行確認
- [x] en/ja 辞書のキー対称＋CP932 ファミリ下限の更新（証拠: web-check 計数）
  - 証拠: `gui-parity`＋smoke 対称検査緑。`gui` ファミリ 195→227
    （RED `gui 227 < 229` を記録して 227 に着地）。web 側
    `DICTIONARIES` 527→505（RED `DICTIONARIES 505 < 527` を記録）
- [x] `cargo test --workspace` / `e2e-gui.sh` / `node --check` /
  `bash -n` 全て緑（証拠: 実行結果）
  - 証拠: workspace 全緑（1177 件等、後述の既存失敗 1 件を除く）、
    e2e-gui 8/8、node --check OK、bash -n OK、web-check 緑（73 件）。
    既存失敗: `no_harvested_transcripts_or_databases_in_tree` が
    `scratch/e2e/store.db`（2026-10-31）と
    `.vulnhunter-fix/tier_judgment.jsonl`（2026-11-16）に反応。
    いずれも本 PBI 以前の残骸で、本差分は触れていない
    （`git status`＋mtime で確認）。`cargo fmt --check` も本差分は
    clean（`tests/site_pages.rs` の差分は base から存在）
- [x] web の config 経路の削除（API＋資産＋e2e 該当部。共有部は残す）
  - 証拠: `handle_config_get/post`＋`read_config_response`＋mod.rs 経路＋
    web ハンドラテスト 4 件＋TCP テスト 2 件＋`web_asset_contracts` の
    旧マーカーを更新。資産: `fetchConfig`/`saveConfig`、settings 状態・
    関数・パネル・言語既定保存ボタン、workflow `open_settings`（guide は
    `copy_cli` へ転送）、i18n 23 キー削除＋`optimize.language` 新設
    （`optimize.js` の流用先）。e2e: 04 の往復部→404 断言、13 の表 3 行→
    `copy_cli`・ブラウザ検証を CTA へ更新。共有部は残置:
    `ConfigResponse`/`read_config_data`（CLI/GUI が使用）、
    `read_profiles_best_effort`/`config_path_for`（meta が使用）、
    検証・保存経路（CLI/GUI が使用）
- [x] spec gui.md と README 両言語を現実へ同期（証拠: コミット）
  - 証拠: gui.md に IPC API (config editor) 節＋Roadmap PBI 15＋
    web-only 文言修正＋floor 227。README.md/ja に Config タブ 2 段落。
    web.md は経路削除を retired 記録（EOL 凍結下の明示同期）

## テスト戦略（t_wadaスタイル）

### 単体テスト
- IPC の検証拒否 pin（ web と同一文言経路）
- 空・不正・権限不足の各腕

### 統合テスト
- web-check 拡張分（辞書対称＋CP932 下限）
- `scripts/smoke-gui-wiring.mjs` の拡張（config 画面結線）

### E2Eテスト
- `e2e-gui.sh` 維持。ブラウザ e2e は追加しない

## 実装アプローチ

- **Outside-In**: Slice 2–3a と同型。編集内容の破壊に備え dry-run か
  確認フローを PBI 10 の方針に合わせる

## 見積もり

3（要チームでの見積もり）

## 技術的考慮事項

- 書込のバックアップ方針は PBI 10 と同一にする
- 編集 UI のテキスト領域は `textContent` 衛生（innerHTML 禁止）

## 実装者向け注記

### 現状コードの確認（着手前に必ず実行すること）

```bash
grep -n "config" src/cli/mod.rs | head -n 10   # PBI 10 の着地点
sed -n '1199,1210p' src/web/api.rs              # POST 検証・永続化の契約
grep -rn "config" gui/dist/app.js | head       # GUI 未実装の確認
```

### 実装手順

1. IPC の RED（拒否 pin 先行）→ GREEN
2. UI＋辞書
3. CP932 下限更新＋smoke 拡張＋web 側削除
4. docs 同期＋全ゲート緑でコミット

### 落とし穴

- 既存内容の破壊は不可逆になりうる。PBI 10 の dry-run/バックアップ方針
  に必ず従う
- ja の検証文言は CP932 gate の walk 対象

## Definition of Done

- [x] 全 BDD シナリオが自動テストまたは実行証拠として担保されている
  - 読む: `config_payload_maps_the_shared_response_to_camel_case`＋
    `config_save_round_trip_writes_and_rereads_through_the_shared_path`
    （正常永続化）。書く・拒否:
    `config_save_refuses_{unknown_harness,…}` 3 件＋
    `config_save_refuses_before_touching_the_disk_and_under_frozen`
    （無書込・frozen 拒否）。経路削除:
    04-actions の 404 断言＋workspace 全緑（削除のコンパイル級担保）。
    実窓の目視は e2e-gui.sh の方針通り省略（privacy 規則）
- [x] `cargo test --workspace` / `e2e-gui.sh` / `web-check` が全て緑
  - 証拠は受入基準 4 箱目と同じ（既存失敗 1 件の注記つき）
- [x] コードレビュー完了（SDD のタスクレビュー + ブランチ全体レビュー）
  - 自己レビュー実施: 差分全走査。共有 helper の振る舞い変更なし
    （`dataTable` 非改変・プロファイル表は手組み）、未使用キー 2 件を
    削除（`config.loading`/`loadFailed`）、frozen 拒否は web 409 の
    文言方針を踏襲。`tests/site_pages.rs` の fmt 差分は base 由来のため
    不干渉。残置した死に CSS（`.settings-*` は cleanup が共用）は報告
    に記録
- [x] グリーン後のリファクタリング完了
  - `mapConfigError` をキー返却の純粋関数に保ち呼び出し側で `t()`、
    `configSelect` で harness/language の重複 select 生成を一本化、
    `between` マーカー更新（`web_asset_contracts`）のみ。以後の
    抽出に値する重複なし
- [x] README（両言語）と spec gui.md の同期済み
