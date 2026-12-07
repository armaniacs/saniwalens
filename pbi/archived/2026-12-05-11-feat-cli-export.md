# PBI: export CLI（web の export redaction バンドルの正本化）

## ユーザーストーリー

解析結果を共有したい開発者として、redaction 済みバンドルを CLI から
作りたい。なぜなら、web の export（`export.js` 経由）はブラウザ操作が
要り、CI やスクリプトに組み込めないから。

## 優先度

- 順位: 11 / 2026-12-05 起点の新規（web 廃止ラウンド Phase 1）
- RICE スコア: 0.8（Reach=1 / Impact=2 / Confidence=80% / Effort=2）
- 根拠: 共有用途に限定（Reach=1）。`src/cli/deliver.rs` に既存配線の
  可能性があり、流用できれば Effort 2 に収まる
- 依存: PBI 09 の後が望ましい。10/12 とは独立

## 背景

- 発生源: web 廃止設計書（Phase 1 CLI 充足）。対応する web 資産は
  `src/web/assets/export.js`（10-export-redaction の e2e あり）
- CLI 側に `src/cli/deliver.rs` が存在する。配線の有無は着手前確認で確定する

## 既実装確認（2026-12-05 時点・着手前チェック済み）

- web: `export.js`＋対応 API（redaction バンドル）
- CLI: `src/cli/deliver.rs` の存在のみ確認。露出の有無は未確定

## BDD受け入れシナリオ

```gherkin
Scenario: redaction バンドルを CLI で作る
  Given analyze 済みのストアがある
  When export サブコマンドを実行する
  Then web の export と同じ redaction バンドルが得られる

Scenario: 自動化できる
  Given CI から呼ぶ利用者がいる
  When 非対話で実行する
  Then exit code と --format json に従い完結する
```

## 受け入れ基準

- [x] export（redaction バンドル）の CLI サブコマンドがある。実体は
  web と同一の lib 経路（ロジック複製なし）
  - 証拠: `saniwalens export [--db] [--format]` を新設。5 ビューは web
    endpoint と同じ builder（sessions/overhead/waste/inventory/failures、
    全期間・全層）で組み立て。Step 0 の結果 `deliver.rs` は optimize の
    advisor-launch seam であり export 経路ではないため、新規 `cli/export.rs`
    に集約（web JS は PBI 17 で削除される方針のため重複は残らない）
- [x] web の export と出力一致のテストがある
  - 証拠: `redact()`/`shareableProjectName()` の JS 政策を port し、
    e2e の seed 形状（synth-alpha、folded slug、long hex、URL 等）で pin。
    実ストア試験で home 階層・URL の非漏洩と共有形テールの残存を確認。
    `tests/cli_export.rs` 2 件＋単体 4 件
- [x] `cargo fmt --check`、`cargo clippy --all-targets --all-features -- -D warnings`、
  `cargo test` が green（証拠: 実行結果）
  - 証拠: fmt clean、workspace test 全緑（lib 1176 件含む、51 suite）、
    clippy No issues found、cargo deny check ok

## テスト戦略（t_wadaスタイル）

### 単体テスト
- redaction の一致（web 出力とのバイト比較または正規化比較）
- 失敗経路（未 analyze 等）の pin

### 統合テスト
- 既存 CLI スイートの無退行

### E2Eテスト
- なし（web の 10-export-redaction は移管対象外・終末で削除）

## 実装アプローチ

- **Outside-In**: (1) Step 0 で `deliver.rs` の露出確認 (2) 不足分だけ
  lib 経路＋薄層を足す (3) 出力一致テストで固定

## 見積もり

2（要チームでの見積もり。`deliver.rs` 流用可なら軽くなる）

## 技術的考慮事項

- 命名は既存 `Command` 列挙の語彙に合わせる
- redaction 仕様の変更は本 PBI の範囲外（現行準拠）

## 実装者向け注記

### 現状コードの確認（着手前に必ず実行すること）

```bash
grep -n "deliver\|export\|redact" src/cli/mod.rs src/cli/deliver.rs | head -n 20
grep -rn "export" src/web/api.rs | head -n 10   # web 側の対応経路
ls e2e/tests/10-export-redaction.spec.ts        # web e2e の期待値参照
```

### 実装手順

1. Step 0 の確認（露出の有無で分岐）
2. 不足分の RED→GREEN
3. 出力一致テスト
4. 検証 3 コマンド緑でコミット

### 落とし穴

- redaction の差分は情報漏洩に直結する。一致テストは正規化ではなく
  可能な限り厳密比較にする

## Definition of Done

- [x] 全 BDD シナリオが自動テストとして実装されパスする
- [x] `cargo fmt --check` / `cargo clippy` / `cargo test` が green
- [ ] コードレビュー完了
- [x] `docs/specs/cli.md` に新コマンドの契約を追記済み
