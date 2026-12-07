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

- [ ] `Command::Web` と dispatch が削除され、`--help` に出ない
- [ ] `src/web/` 全体・web 資産・web 由来 e2e・`web-check.mjs` 一式が削除済み
- [ ] `justfile` の web-check/e2e 系レシピと CI の web ジョブが削除済み
      （`e2e-gui.sh` と GUI スモークは存続）
- [ ] 残骸 grep が空（証拠: コマンド出力）
- [ ] `cargo fmt --check` / `cargo clippy --all-targets --all-features -- -D warnings` /
  `cargo test` / `cargo deny check` / `cargo build --release` が全て緑
- [ ] `docs/specs/web.md` は `archived/` へ移動、README の EOL 帯は終了宣言に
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

- [ ] 全 BDD シナリオが実行証拠として担保されている
- [ ] 残骸 grep 空＋全ゲート緑＋release ビルド成功
- [ ] コードレビュー完了（削除差分のレビュー＋全体確認）
- [ ] README（両言語）・CHANGELOG・spec アーカイブの同期済み
