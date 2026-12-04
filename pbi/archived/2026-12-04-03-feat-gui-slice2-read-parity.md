# PBI: Tauri ネイティブ GUI Slice 2（残り 6 ビュー + SVG チャートで web と読み取りパリティ）

## ユーザーストーリー

コーディングエージェントの設定を手入れする開発者として、
ネイティブウィンドウで web GUI と同じ全ての所見（failures / stuck /
trend / models / sessions / prompts とチャート）を読みたい。なぜなら、
「ブラウザを開く理由が GUI に無いタブがあるからだけ」という状態は、
ネイティブ GUI が第一の表面になることを妨げるから。

## 優先度

- 順位: 03 / 2026-12-04 起点の新規（Slice 1 の 01、install-gui の 02 に続く）
- RICE スコア: 1.7（Reach=2 / Impact=2 / Confidence=85% / Effort=2）
- 根拠: Slice 1 で workspace 化・IPC・フロントエンドの型・ゲート類が
  済んでおり、残りは同一の縦パターン（seam 公開 → IPC → タブ）の反復。
  不確実性はチャート移植の粒度のみ（Effort は Slice 1 の 2.5 より軽い）
- 依存: Slice 1（pbi/2026-12-04-01、着地済み）。PBI 04 / 05 との順序は
  ロードマップ順で、本 PBI の完了は 04 / 05 の前提ではない

## 背景

- 発生源: Slice 1 完了後のユーザー確認（2026-12-04、Doctor を目視した
  直後の「残りのビューは」という流れ）。`docs/specs/gui.md` Roadmap の
  Slice 2 をそのまま起票する
- 不変の設計: Slice 1 と同じく「GUI は `src/cli/views/*` の
  `build_*_payload` を呼ぶ薄い IPC 翻訳層。指標を再実装しない」。
  チャートも web 資産（`charts.js` / `charts_extra.js`）の**設計移植**で
  あり、描画ライブラリの持ち込みはしない（ゼロビルド契約の維持）
- spec: 本 PBI は spec gui.md Roadmap Slice 2 の実装であり、完了時に
  Roadmap の「landed」表記と本文を現実へ同期する

## 既実装確認（2026-12-04 時点・着手前チェック済み）

- web: `GET /api/views/{failures,stuck,trend,models,sessions,prompts}` の
  型付きレスポンスは実装済み（src/web/api.rs:130-204）。ビルダーは
  `src/cli/views/{同名}.rs` にあり、現状 `pub(crate)`
- GUI: `get_view` は `doctor|waste|inventory|usage` のみ受付
  （`parse_view_params` が未知値を拒否）。6 ビューの IPC・タブ・辞書は
  未実装。チャートも gui/dist には無い
- チャート設計の参照: `src/web/assets/charts.js` / `charts_extra.js`
  （`createElementNS` ベースのインライン SVG）。`views.js` にも SVG 記述
  がある（grep 済み）
- 新依存の可能性: なし（読み取り専用。`tauri-plugin-dialog` 等は
  PBI 04 / 05 の範囲）

## BDD受け入れシナリオ

```gherkin
Scenario: web にある 6 つの読み取りビューが GUI にも出る
  Given analyze 済みのストアがある
  When failures / stuck / trend / models / sessions / prompts の
    各タブを開く
  Then 各ビューは web /api/views/* と同じ型付きペイロードを UI に
    写像した表（と、web で図がある範囲はチャート）を表示する
  And 既存の 4 タブと en/ja 切替、race guard、空状態の挙動は
    変わらない

Scenario: trend のチャートはゼロビルドのままで描かれる
  Given ストアに複数日分のデータがある
  When trend タブを開く
  Then チャートがインライン SVG で描かれる
  And 外部 CDN へのリクエストも npm ビルドも発生しない

Scenario: 未知のビュー名は従来どおり拒否される
  Given GUI が起動している
  When get_view に 10 ビュー名以外の値が渡る
  Then エラーパネルが表示されて動作を続け、クラッシュしない
```

## 受け入れ基準

- [x] 6 ビューのビルダー（と必要な payload 型）が **additive に** pub 化
  され、`get_view` が 10 ビュー名を受け付ける。未知値の拒否は
  現行の語彙ヒント付きエラーのままである（証拠: d5e89a3 +
  view_name_parses_the_ten_views_and_rejects_the_rest）
- [x] gui/dist に 6 タブが追加され、en/ja 辞書のキー対称が保たれる
  （CP932 ゲートの `gui` ファミリ下限を現行計数へ引き上げ、
  fixture による失敗経路 pin は維持）（証拠: web-check の gui-parity +
  cp932-gui 緑、下限135）
- [x] trend（および web で図を持つ他ビューのうち移植すると判断した
  範囲）のチャートがインライン SVG で描かれる。ライブラリ / CDN /
  ビルド工程の追加はしない。移植を切り詰めた箇所はその判断を
  実装報告に記録する（証拠: 368508d のコミットメッセージ該当行）
- [x] sessions / prompts など行数の増えやすいビューで、rail の
  window / scope 入力が効く（web のパラメータ語彙と同じ解析経路を
  通る）（証拠: d5e89a3 の ViewParams pair＋parse_pair_window 同一経路、
  on-window 確認はユーザー手順へ）
- [x] `cargo test --workspace` 既存スイート無退行、`e2e-gui.sh`
  全検証緑、`node --check`、`bash -n` 緑（証拠: 69d1530 時点で
  1523件・8/8・node-check・bash-n 全緑、ブランチ最終レビューで再確認）
- [x] README（両言語）の GUI 節のビュー列挙と spec gui.md Roadmap を
  実装後の現実へ同期（証拠: 69d1530＋spec精度1行修正）

## テスト戦略（t_wadaスタイル）

### 単体テスト
- `parse_view_params` の拡張: 10 ビュー名の受入 + 未知値拒否の pin
  （既存テストの延長で失敗経路は `.expect` で固定）
- 6 ビューそれぞれの空ストア腕が web ハンドラと一致することの pin
  （Slice 1 の `empty_view_json_mirrors_the_web_store_less_arms` の
  拡張。ALL 時に window オブジェクトを欠く等の細かい形状も含む）

### 統合テスト
- web-check の拡張: CP932 gui ファミリの下限更新 + en/ja キー対称。
  既存の web 資産向け gate は無変更でグリーンを維持

### E2Eテスト
- `e2e-gui.sh` は 8 検証のまま通る（frontend 存在検査の拡張は不要）
- ヘッドレス DOM スモーク（Task 3 の実装者が使った方式）で 6 タブの
  起動・描画を確認する。**この PBI でスモーク driver を trim して
  commit する**（台帳 m18 の回収。フロントエンドの行動証拠を
  セッションを超えて残す）

## 実装アプローチ

- **Outside-In**: (1) red: ビュー名パースのテストに 6 名を追加して
  失敗 → (2) ビルダー pub 化（additive のみ）と get_view 拡張で green →
  (3) 空ストア腕の pin テスト → (4) gui/dist にタブ・辞書・表
  （既存 `dataTable` / `el()` の流儀を再利用）→ (5) チャート移植
  （charts.js / charts_extra.js を読んで設計を写像。React 化や
  ライブラリ化はしない）→ (6) CP932 下限更新（RED → GREEN）→
  (7) docs 同期
- SDD で実行する場合のタスク分解の目安: Task A（seam + IPC + 単体）、
  Task B（6 タブの表 + 辞書）、Task C（チャート移植 + CP932）、
  Task D（スモーク driver commit + docs）。タスクレビューを毎回挟む

## 見積もり

5（要チームでの見積もり）

## 技術的考慮事項

- 依存関係: Slice 1 のみ。PBI 04 / 05 とは独立（順序はロードマップ準拠）
- テスタビリティ: ビルダーは既に web で合同テスト済み。GUI 側は
  「写像と空状態」にテストを集中させる（指標の再テストをしない）
- 非機能: ゼロビルド維持（charts の移植も生の ES module）、
  CP932 ゲートの ja 文字、`textContent` 衛生（チャートのラベル含む）
- 可視性変更は additive のみ（`cargo semver-checks` が CI で証明）

## 実装者向け注記

### 現状コードの確認
（着手前に必ず実行すること）
```bash
grep -n "FailuresPayload\|StuckPayload\|TrendPayload\|ModelsPayload\|SessionsPayload\|PromptsPayload" src/web/api.rs | head
grep -n "pub(crate) fn build_" src/cli/views/{failures,stuck,trend,models,sessions,prompts}.rs
grep -n "parse_view_params\|\"doctor\"" gui/src-tauri/src/lib.rs | head
ls src/web/assets/charts*.js
```
2026-12-04 時点: web の型付きレスポンス 6 種は実装済み（api.rs:130-204）、
ビルダーは `pub(crate)`、GUI は 4 ビューのみ、charts 資産は 2 ファイル。
6 ビューの GUI 実装は**未実装であることを確認済み**。

### 実装手順
1. gui クレートのビュー名パース テストに 6 名を追加（red）
2. ビルダーと payload 型の pub 化（additive。Slice 1 の seam 表コメント
   流儀を踏襲）+ `get_view` 拡張 + 空ストア腕の pin テスト（green）
3. gui/dist: 6 タブ・辞書（en/ja 対称）・表描画。race guard と
   `[hidden]` 契約は既存実装をそのまま使う
4. チャート移植: `charts.js` / `charts_extra.js` の設計を生 SVG +
   ES module に写像。web 固有のインタラクション（hover の高度な
   挙動等）は切り詰めてよい ― 判断を報告に残す
5. CP932 ゲート: `GUI_FAMILY_MINIMUMS.gui` を現行計数へ更新
   （fixture RED 経路は既存のまま機能する）
6. スモーク driver の trim + commit（台帳 m18 回収）
7. README（両言語）と spec gui.md の同期

### 落とし穴
- ペイロード形状は「envelope camelCase + 中身 snake_case」（Slice 1 と
  同型）。charts.js を写像するとき、web の JS が読む field 名と
  GUI の payload の field 名の差に注意（Task 3 レビューが確認した
  `cd_pct` / `sub_tokens` 等の先例）
- sessions / prompts は行数が大きい。web が window パラメータで絞る
  挙動を GUI も踏むこと（rail の window が空なら既定に委ねる）
- チャートの軸ラベル・凡例の ja 文字も CP932 ゲートの walk 対象
- `trend` の系列名など、web 側 i18n 辞書にあるキーを GUI 辞書へ
  直訳で写しても、web-check の dead-key 検査（assets.rs の
  ファミリ）は GUI 辞書を見ない。web 側 gate を壊さないこと
- ビュー名の語彙ヒント（未知値エラーの文言）を 10 名分へ更新し忘れる
  （テストが語彙ヒントの内容を pin しているので落ちるはず）

## Definition of Done

- [x] 全 BDD シナリオが自動テストまたは実行証拠として担保されている
- [x] `cargo test --workspace` / `e2e-gui.sh` / `web-check` が全て緑
- [x] コードレビュー完了（SDD のタスクレビュー + ブランチ全体レビュー）
- [x] グリーン後のリファクタリング完了
- [x] README（両言語）と spec gui.md の同期済み
