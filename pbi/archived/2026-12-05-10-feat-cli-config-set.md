# PBI: config 書き換え CLI（web の config 編集の正本化）

## ユーザーストーリー

設定をスクリプトで整えたい開発者として、`config.toml` の読み書きを
CLI から行いたい。なぜなら、web の config 編集（`GET /api/config`・
`POST /api/config`）はブラウザ前提で、自動化や GUI からの再利用に
向かないから。

## 優先度

- 順位: 10 / 2026-12-05 起点の新規（web 廃止ラウンド Phase 1）
- RICE スコア: 1.1（Reach=2 / Impact=2 / Confidence=80% / Effort=3）
- 根拠: config 操作は全 harness 利用者の対象（Reach=2）。GUI config 編集
  （PBI 15）の前提になる。検証経路の流用で Effort は 3 に収まる見込み
- 依存: PBI 09（EOL 宣言）の後が望ましい。10/11/12 同士は独立

## 背景

- 発生源: web 廃止設計書（Phase 1 CLI 充足）。対応する web 経路は
  `src/web/api.rs:1113-1210`（`GET /api/config` の読取と `POST /api/config`
  の検証＋永続化）。loader は `/api/meta` と同じ `config_file::load`
- CLI には config 書き換えサブコマンドが存在しない（2026-12-05 時点・grep 済み）

## 既実装確認（2026-12-05 時点・着手前チェック済み）

- web: `GET /api/config`（api.rs:1190 付近）・`POST /api/config`（api.rs:1199 付近）
- CLI: config 書き換えの `Command` バリアントなし（`src/cli/mod.rs` grep 済み）
- GUI: config 編集 UI なし

## BDD受け入れシナリオ

```gherkin
Scenario: config を CLI で読む
  Given 有効な config.toml がある
  When config 読取サブコマンドを実行する
  Then web の GET /api/config と同じ内容が返る

Scenario: config を CLI で書く
  Given config.toml がある
  When 不正な内容で書込サブコマンドを実行する
  Then web の POST /api/config と同じ検証で拒否される
  And 正常な内容では永続化される

Scenario: 自動化できる
  Given スクリプトから呼ぶ利用者がいる
  When stdin/args で内容を渡す
  Then 非対話で完結し、exit code と --format json に従う
```

## 受け入れ基準

- [x] config 読取・書込の CLI サブコマンドがある。検証は web の
  `POST /api/config` と同一経路（ロジック複製なし。loader は
  `config_file::load` を使う）
  - 証拠: `saniwalens config`（読取）/`--set`（書込）を新設。検証と保存は
    `config_file::apply_config_update` に集約し、web ハンドラと CLI が同じ
    関数を呼ぶ。`read_config_data` も web と CLI で共有
- [x] web の同等経路と入出力一致のテストがある（正常・検証拒否の両腕）
  - 証拠: `tests/cli_config.rs` 3 件（読取 JSON・書込往復・拒否時は無書込）、
    `config_file` 共有経路 4 件（6 件の拒否文言・無書込・upsert 保存・
    untouched 無書込）、`cli::config` 4 件。既存 web ハンドラテストは
    無変更で全緑（同一経路のため）
- [x] `--format json` と exit code が既存 CLI 語彙に従う
  - 証拠: `--format` は table|markdown|json（`parse_format` 共有）。
    JSON は `GET /api/config` と同じ構造体。成功 exit 0、不正 exit 非0
   （統合テストで確認）
- [x] `cargo fmt --check`、`cargo clippy --all-targets --all-features -- -D warnings`、
  `cargo test` が green（証拠: 実行結果）
  - 証拠: fmt clean、workspace test 全緑（lib 1172 件含む、0 失敗）、
    clippy No issues found、cargo deny check ok

## テスト戦略（t_wadaスタイル）

### 単体テスト
- 書込検証の失敗経路（不正 TOML・権限不足）を `.expect` で pin
- web 同等経路との入出力一致（正常・拒否の両腕）

### 統合テスト
- 既存 CLI スイートの無退行（`cargo test`）

### E2Eテスト
- なし（web e2e は本 PBI の対象外）

## 実装アプローチ

- **Outside-In**: (1) red: dry-run 読取テスト→失敗 (2) lib 経路＋CLI 薄層で
  green (3) web 一致テストで固定。1 コマンド 1PBI の縦スライス

## 見積もり

3（要チームでの見積もり）

## 技術的考慮事項

- 命名は既存 `Command` 列挙の語彙に合わせ、spec 先行（衝突回避）
- 書込はバックアップ方針を Cleanup の plans/backups 流儀と揃えるか PBI 内で決める

## 実装者向け注記

### 現状コードの確認（着手前に必ず実行すること）

```bash
sed -n '1113,1210p' src/web/api.rs        # config ハンドラの読取・検証・永続化
grep -rn "config_file::load" src/ | head  # loader の共有点
grep -n "enum Command" -A 5 src/cli/mod.rs | head -n 20  # 命名位置の特定
```

### 実装手順

1. 読取の dry-run テスト（red）
2. lib 経路＋CLI 薄層（green）
3. web 一致テスト（正常・拒否）
4. 検証 3 コマンド緑でコミット

### 落とし穴

- web の検証文言を変えると既存 web テスト（api.rs 内）が落ちる。
  文言は変えず経路だけ共有する
- 書込時のファイル権限・行末は Cleanup の教訓（handoff 権限・行末維持）を踏む

## Definition of Done

- [x] 全 BDD シナリオが自動テストとして実装されパスする
- [x] `cargo fmt --check` / `cargo clippy` / `cargo test` が green
- [ ] コードレビュー完了
- [x] `docs/specs/cli.md` に新コマンドの契約を追記済み
