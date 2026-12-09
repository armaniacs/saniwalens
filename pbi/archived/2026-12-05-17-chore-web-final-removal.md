# PBI: web 一掃（終末。`saniwalens web` と資産・e2e・spec の削除）

## ユーザーストーリー

saniwalens を保守する開発者として、web UI の残骸を一掃して終了宣言したい。
なぜなら、全機能の移植が終わっても残骸が残れば、ビルド・テスト・文書の
すべてに死んだ参照が残り、保守コストが下がらないから。

## 優先度

- 順位: 17 / 2026-12-05 起点の新規（web 廃止ラウンドの終末）
- RICE スコア: 1.0（Reach=1 / Impact=3 / Confidence=100% / Effort=3）
- 根拠: 廃止の完成そのもの（Impact=3）。削除範囲は確定済みで
  Confidence=100%。e2e/CI 配線の整理で Effort=3
- 依存: PBI 09–16 の全完了が前提。単独で着手禁止

## 背景

- 発生源: web 廃止設計書（Phase 3 終末）。PBI 09–16 で全機能が CLI＋GUI に
  移り、web は残骸のみになる想定
- 削除対象（2026-12-05 時点）: `src/web/` 全体（`api.rs`・`server.rs`・
  `http.rs`・`jobs.rs`・`optimize.rs`・`optimize_transact.rs`・`query.rs`・
  `assets/` 全16js＋html/css）、web 由来 e2e、`web-check.mjs` 一式、
  `Command::Web`、`justfile` の web レシピ、CI の web ジョブ

## 既実装確認（2026-12-05 時点・着手前チェック済み）

- `src/web/` に 13 rs＋資産 16js が存在する
- `e2e/tests/` に web 用 spec 17 件（00–16）が存在する
- `e2e/scripts/web-check.mjs` が syntax＋node:test 群の入口になっている
- `justfile` に web-check/e2e/e2e-smoke/e2e-summary レシピがある

## BDD受け入れシナリオ

```gherkin
Scenario: web コマンドが存在しない
  Given 終末 PBI が閉じたリポジトリがある
  When saniwalens --help を見る
  Then web サブコマンドは出ない

Scenario: 残骸がない
  Given 同じリポジトリがある
  When web 由来の参照を grep する
  Then src・e2e・justfile・CI に残骸がない
  And 全ゲートが緑である

Scenario: 設計記録が残る
  Given 同じリポジトリがある
  When docs/specs を見る
  Then web.md は archived にあり、終了宣言が CHANGELOG にある
```

## 受け入れ基準

- [x] `Command::Web` と dispatch が削除され、`--help` に出ない
- [x] `src/web/` 全体・web 資産・web 由来 e2e・`web-check.mjs` 一式が削除済み
- [x] `justfile` の web-check/e2e 系レシピと CI の web ジョブが削除済み
      （`e2e-gui.sh` と GUI スモークは存続）
- [x] 残骸 grep が空（証拠: コマンド出力）
- [x] `cargo fmt --check` / `cargo clippy --all-targets --all-features -- -D warnings` /
  `cargo test` / `cargo deny check` / `cargo build --release` が全て緑
- [x] `docs/specs/web.md` は `archived/` へ移動、README の EOL 帯は終了宣言に
      書換え、CHANGELOG に終了宣言行（証拠: コミット）

## テスト戦略（t_wadaスタイル）

### 単体テスト
- 削除後に `cargo test --workspace` 全緑（web 起因テストの消失を確認）

### 統合テスト
- `cargo build --release` で配布物が壊れないこと
- CI の残存ジョブ全緑

### E2Eテスト
- `e2e-gui.sh` 8/8 維持（削除対象外の証拠）

## 実装アプローチ

- 削除→検証の順。1 コミットにまとめず、削除と文書更新を分けて
  レビュー可能にする（2 コミット推奨）

## 見積もり

3（要チームでの見積もり）

## 技術的考慮事項

- `web-check.mjs` は温存しない（空ゲート禁止）。web 対象ゼロで削除する
- `archived/` への移動は `git mv` で履歴を保つ
- 削除漏れの常套句: `webview`・`website` は対象外。grep 除外を明記する

## 実装者向け注記

### 現状コードの確認（着手前に必ず実行すること）

```bash
ls src/web/ src/web/assets/              # 削除範囲の確定
ls e2e/tests/ e2e/scripts/               # web 由来ファイルの確定
grep -n "web" justfile .github/workflows/e2e.yml | head -n 20  # 配線の確定
```

### 実装手順

1. 削除の実行（src・e2e・配線）
2. 残骸 grep の空確認
3. 全ゲート＋release ビルドの緑確認
4. 文書更新（web.md 移動・README 書換え・CHANGELOG）
5. 2 コミットに分けて push

```bash
grep -rni "saniwalens web\|/api/views\|web-check" src/ e2e/ justfile .github/ --include="*.rs" --include="*.mjs" --include="*.yml" --include="justfile" | grep -v -i "webview\|website"; echo "残骸grep exit: $?"
```

### 落とし穴

- `e2e/package.json` の `web-check` スクリプトと `playwright` 依存の扱いを
  決める（完全撤去か GUI 用に残すか）。PBI 内で明記する
- deny/lock の整理（web 由来の依存が消える場合の `Cargo.lock` 更新）

## Definition of Done

- [x] 全 BDD シナリオが実行証拠として担保されている
- [x] 残骸 grep 空＋全ゲート緑＋release ビルド成功
- [x] コードレビュー完了（削除差分のレビュー＋全体確認）
- [x] README（両言語）・CHANGELOG・spec アーカイブの同期済み

## 実施記録（PBI-17 着手時確定・落とし穴の明記）

### e2e / playwright 決定: 完全撤去

- `e2e/` ディレクトリ全体を削除する（`package.json`・`package-lock.json`・
  `playwright.config.ts`・`helpers/`・`tests/*.spec.ts` 17 件・web 由来
  `scripts/*.mjs` 一式）。playwright 依存も lock ごと消える。
- 理由: e2e/ の中身は 100% web ダッシュボード由来だった。Playwright
  browser suite（`tests/`＋`helpers/`＋config）は GUI 用に残す理由がない
  （GUI e2e は `scripts/e2e-gui.sh` が別口で担う）。junit 集計系
  （`junitagg.mjs`・`junit-summary.mjs`・`keydiff.test.mjs`・
  `first-paint.test.mjs`・fixture 群）は junit.xml の生産者（Playwright
  reporter）と共に死ぬため同時撤去し、空ゲートを残さない。
- GUI 用に残すのは辞書ゲートのみで、置き場所を `e2e/` から `scripts/` へ
  移す（下記）。`e2e/` という器自体は残さない。

### GUI 辞書ゲートの継承（`just gui-check`）

- 移設: `e2e/scripts/cp932-check.mjs` → `scripts/cp932-check.mjs`
  （web i18n walk `jaDisplayEntries` を削除し GUI walk のみに縮小）、
  `cp932-gui.test.mjs`・`gui-parity.test.mjs`・`keydiff.mjs`・
  `cp932-generate.mjs`・`fixtures/cp932-violating-gui.app.js` →
  `scripts/` 配下（`appUrl` の `../gui/dist/app.js` 修正ほか）。
- 新規 `just gui-check`（＝`node --test scripts/cp932-gui.test.mjs
  scripts/gui-parity.test.mjs`）＋ `make gui-check`。
  CI は `.github/workflows/ci.yml` の check ジョブに `setup-node`＋同
  コマンドを追加し、全 OS（ubuntu/macos/windows）で回す。旧 `web-check`
  が ubuntu（e2e.yml）のみだったのに対し、実行範囲は広がる。
- 削除した `just web-check` / `e2e` / `e2e-smoke` / `e2e-summary`、
  `make e2e` / `e2e-smoke`、`.github/workflows/e2e.yml`（Playwright
  Chromium 全体）は復活させない。

### deny / lock の整理

- `tiny_http`・`ctrlc` は web 専用依存だったため `Cargo.toml` から削除し、
  `Cargo.lock` を更新する。
- ついでに yanked されていた `serde` 系（1.0.229 → 1.0.230）へ
  `cargo update -p serde` で上げる（deny の `yanked` error 解消。
  CI の main 赤の原因だった既存 issue を本 PBI のゲート達成に必要なので
  同梱する）。

### 共有部の移設マップ（削除ではなく再配置するもの）

- `src/web/optimize_transact.rs` → `src/cli/optimize_transact.rs`
  （`pub mod`。`global_root_for`・`adopt_project_roots` も同モジュールへ
  移動。GUI の `adopt_project_roots_gui` ミラーは共有版に一本化）。
- `src/web/query.rs` → `src/cli/query.rs`（`pub mod`。`WebError` をやめ
  `ParamError{code,message}` に。web 専用 fn は持たない）。
- `ConfigResponse`・`ConfigProfile`・`read_config_data`・
  `config_db_for_harness` → `src/cli/config.rs`（`pub mod config` 化）。
- SQL 上限 3 定数 → `src/store/mod.rs`（bounded 照会 API の隣）。
- `redact_paths` → `gui/src-tauri/src/redact.rs`（GUI のみが使う純粋関数）。
- `ErrorCategory::WebError`（`core/friction.rs`）は fetched-URL 分類で
  web ダッシュボードと無関係のため残す。

### semver 懸念の事前検証

- `pub mod web` 削除は lib 公開 API の破壊的変更だが、`cargo-semver-checks
  --baseline-rev v0.6.10` は現行 main でも `0 checks: 0 pass, 279 skip`
  （version `0.0.0` のため全 lint skip）で緑だった。削除後も同条件で
  再実行し、skip のまま緑であることを確認する。

### PBI-13 残件の扱い

- PBI-13 が PBI-17 へ繰り延べた「web SQL 経路の削除」は、
  `src/web/api.rs` の SQL ハンドラ群（`/api/sql/schema`・`POST /api/sql`）
  の削除で完了する（`src/web/` 全体削除に内包）。GUI の SQL パネルは
  PBI-13 着地時点で既に CLI `Sql` と同一の `store` 経路で動いており、
  本 PBI での追加作業は不要。よって PBI-13 の残件ボックスは本 PBI の
  close と同時に閉じる。
